// One offline session for a sequence of independently framed utterances.
#include <transcribe.h>

#include <algorithm>
#include <charconv>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

namespace {
constexpr unsigned max_bytes = 16 * 1024 * 1024;

// Keep even direct prints from backend drivers off the protocol pipe.
FILE *protocol_output() {
#ifdef _WIN32
    if (_setmode(0, _O_BINARY) < 0 || _setmode(1, _O_BINARY) < 0) return nullptr;
    int fd = _dup(1);
    if (fd < 0 || _dup2(2, 1) < 0) return nullptr;
    return _fdopen(fd, "wb");
#else
    int fd = dup(1);
    if (fd < 0 || dup2(2, 1) < 0) return nullptr;
    return fdopen(fd, "wb");
#endif
}

void quoted(FILE *out, const char *s) {
    std::fputc('"', out);
    for (; s && *s; ++s) {
        unsigned char c = *s;
        if (c < 32) {
            std::fprintf(out, "\\u%04x", unsigned(c));
        } else {
            if (c == '"' || c == '\\') std::fputc('\\', out);
            std::fputc(c, out);
        }
    }
    std::fputc('"', out);
}

template<class T>
bool number(std::string_view word, T &value) {
    if (word.empty()) return false;
    auto end = word.data() + word.size();
    auto result = std::from_chars(word.data(), end, value);
    return result.ec == std::errc{} && result.ptr == end;
}

struct Request {
    uint64_t id;
    std::string language;
    unsigned bytes;

    bool parse(std::string_view line) {
        auto sep = line.find(' ');
        if (sep == line.npos || !number(line.substr(0, sep), id)) return false;
        line.remove_prefix(sep + 1);
        sep = line.find(' ');
        if ((sep < 2 || sep > 3) && line.substr(0, sep) != "auto") return false;
        language = line.substr(0, sep);
        for (char c : language) if (c < 'a' || c > 'z') return false;
        return number(line.substr(sep + 1), bytes) && bytes <= max_bytes && bytes % 2 == 0;
    }
};

bool decode(FILE *out, transcribe_session *session, const Request &request) {
    std::vector<float> pcm(request.bytes / 2);
    bool silent = true;
    unsigned char chunk[8192];
    for (size_t pos = 0; pos < request.bytes;) {
        size_t count = std::min<size_t>(request.bytes - pos, sizeof chunk);
        if (std::fread(chunk, 1, count, stdin) != count) return false;
        for (size_t i = 0; i < count; i += 2) {
            int sample = chunk[i] | (chunk[i + 1] << 8);
            if (sample >= 32768) sample -= 65536;
            silent &= sample == 0;
            pcm[(pos + i) / 2] = sample / 32768.0f;
        }
        pos += count;
    }

    const char *text = "";
    const char *error = nullptr;
    if (!silent) {
        transcribe_run_params params;
        transcribe_run_params_init(&params);
        params.language = request.language == "auto" ? nullptr : request.language.c_str();
        auto status = transcribe_run(session, pcm.data(), static_cast<int>(pcm.size()), &params);
        if (status == TRANSCRIBE_OK || status == TRANSCRIBE_ERR_OUTPUT_TRUNCATED ||
            status == TRANSCRIBE_ERR_OUTPUT_REPETITION) {
            text = transcribe_full_text(session);
        }
        if (status != TRANSCRIBE_OK && status != TRANSCRIBE_ERR_INPUT_TOO_SHORT) {
            error = transcribe_status_string(status);
        }
    }
    std::fprintf(out, "{\"id\":%llu,\"text\":", static_cast<unsigned long long>(request.id));
    quoted(out, text);
    if (error) {
        std::fputs(",\"error\":", out);
        quoted(out, error);
    }
    std::fputs("}\n", out);
    return !std::ferror(out) && std::fflush(out) == 0;
}

int serve(int argc, const char *const *argv) {
    if ((argc != 6 && argc != 8) || std::string_view(argv[1]) != "--resident-stdio-v1" ||
        std::string_view(argv[2]) != "-m" || !*argv[3] || std::string_view(argv[4]) != "--backend") return 2;

    transcribe_log_set(nullptr, nullptr);
    transcribe_model_load_params load;
    transcribe_model_load_params_init(&load);
    std::string_view backend = argv[5];
    if (backend == "auto") load.backend = TRANSCRIBE_BACKEND_AUTO;
    else if (backend == "cpu") load.backend = TRANSCRIBE_BACKEND_CPU;
    else if (backend == "metal") load.backend = TRANSCRIBE_BACKEND_METAL;
    else if (backend == "vulkan") load.backend = TRANSCRIBE_BACKEND_VULKAN;
    else if (backend == "cuda") load.backend = TRANSCRIBE_BACKEND_CUDA;
    else return 2;
    transcribe_session_params options;
    transcribe_session_params_init(&options);
    if (argc == 8 && (std::string_view(argv[6]) != "--threads" || !number(argv[7], options.n_threads) ||
                      options.n_threads < 1 || options.n_threads > 1024)) return 2;

    std::unique_ptr<FILE, decltype(&std::fclose)> output(protocol_output(), std::fclose);
    if (!output) return 1;
    transcribe_session *raw = nullptr;
    auto status = transcribe_open(argv[3], &load, &options, &raw);
    if (status != TRANSCRIBE_OK) {
        const char *kind = status == TRANSCRIBE_ERR_BACKEND ? "backend" :
                           status == TRANSCRIBE_ERR_OOM ? "memory" : "model";
        std::fprintf(output.get(), "{\"type\":\"error\",\"version\":1,\"kind\":\"%s\",\"error\":", kind);
        quoted(output.get(), transcribe_status_string(status));
        std::fputs("}\n", output.get());
        std::fflush(output.get());
        return 1;
    }
    std::unique_ptr<transcribe_session, decltype(&transcribe_session_free)> session(raw, transcribe_session_free);
    if (std::fputs("{\"type\":\"ready\",\"version\":1,\"audio\":\"pcm_s16le\",\"rate\":16000,\"channels\":1,\"auto\":true,\"warmup\":true}\n",
                   output.get()) < 0 || std::fflush(output.get()) != 0) return 1;

    // A malformed header has no trustworthy frame boundary. Never scan PCM for a new line.
    std::string line;
    for (;;) {
        int c = std::fgetc(stdin);
        if (c == EOF) return line.empty() && std::feof(stdin) ? 0 : 1;
        if (c == '\n') {
            Request request;
            if (!request.parse(line) || !decode(output.get(), session.get(), request)) return 1;
            line.clear();
        } else if (c < 32 || c > 126 || line.size() >= 64) {
            return 1;
        } else {
            line += static_cast<char>(c);
        }
    }
}
} // namespace

#ifdef _WIN32
// Rust passes the model path as UTF-16. The library expects UTF-8 even on Windows.
int wmain(int argc, wchar_t **argv) {
    std::vector<std::string> utf8(argc);
    std::vector<const char *> args;
    for (int i = 0; i < argc; ++i) {
        int n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, argv[i], -1, nullptr, 0, nullptr, nullptr);
        if (!n) return 2;
        utf8[i].resize(n);
        if (!WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, argv[i], -1, utf8[i].data(), n, nullptr, nullptr)) return 2;
        args.push_back(utf8[i].c_str());
    }
    return serve(argc, args.data());
}
#else
int main(int argc, char **argv) { return serve(argc, argv); }
#endif
