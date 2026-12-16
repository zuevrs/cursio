// The recognizers that ship with macOS, driven by audio FILES, for the speech comparison.
//
// Build (nothing is installed, nothing leaves the build folder):
//   swiftc -O -swift-version 5 -parse-as-library -target arm64-apple-macos15.0 \
//     -module-cache-path BUILD/modules builtin_mac.swift -o BUILD/builtin_mac
//
// Use (the protocol is the one in measure.py):
//   builtin_mac probe --api analyzer|sfspeech --lang ru|en [--fixture-dictation on|off]
//   builtin_mac run   --api analyzer|sfspeech --lang ru|en --list FILE [--fixture-dictation on|off]
//
// Three rules the code keeps on purpose:
//   1. It never asks for a permission, never downloads a language asset and never touches the network.
//      A recognizer that is not already allowed and installed is reported as unavailable, with the reason
//      and a short gap code.
//   2. It reads audio files only. It never opens a microphone.
//   3. It changes no setting. System Dictation is only READ (the preference of the assistant); a computer on
//      which it is off gets the gap `dictation_off`, and nothing here turns it on. `--fixture-dictation` says
//      what the setting is for a test of that path, and the probe then reports `dictation_source: fixture`.
//
// `analyzer` is SpeechAnalyzer with SpeechTranscriber (macOS 26 and later). `sfspeech` is SFSpeechRecognizer
// forced to on-device recognition (macOS 15 and later); it needs system Dictation on, and it runs only for a
// process that was already allowed to use speech recognition, which a bare command line tool usually is not.

import AVFoundation
import Foundation
import Speech

func nowMs() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1_000_000.0 }

func emit(_ object: [String: Any]) {
    guard let data = try? JSONSerialization.data(withJSONObject: object, options: [.sortedKeys]) else { return }
    FileHandle.standardOutput.write(data)
    FileHandle.standardOutput.write(Data([0x0a]))
}

func localeFor(_ lang: String) -> Locale {
    switch lang {
    case "ru": return Locale(identifier: "ru-RU")
    case "en": return Locale(identifier: "en-US")
    default: return Locale(identifier: lang)
    }
}

func systemName() -> String { ProcessInfo.processInfo.operatingSystemVersionString }

func authorizationName(_ status: SFSpeechRecognizerAuthorizationStatus) -> String {
    switch status {
    case .notDetermined: return "notDetermined"
    case .denied: return "denied"
    case .restricted: return "restricted"
    case .authorized: return "authorized"
    @unknown default: return "unknown"
    }
}

// MARK: SFSpeechRecognizer

struct Verdict {
    var available: Bool
    var reason: String
    var details: [String: Any]
    var gap: String? = nil
}

/// What a test says system Dictation is; nil means "read the real setting".
var fixtureDictation: String? = nil

/// System Dictation as the person set it: "on", "off", or "unknown" when the computer does not say. Read only.
func dictationState() -> String {
    if let fixture = fixtureDictation { return fixture }
    let value = CFPreferencesCopyAppValue("Dictation Enabled" as CFString, "com.apple.assistant.support" as CFString)
    if let flag = value as? NSNumber { return flag.boolValue ? "on" : "off" }
    return "unknown"
}

func probeLine(_ engine: String, _ verdict: Verdict) -> [String: Any] {
    var line: [String: Any] = ["type": "probe", "engine": engine, "available": verdict.available, "reason": verdict.reason, "details": verdict.details]
    if let gap = verdict.gap { line["gap"] = gap }
    return line
}

func sfspeechVerdict(_ locale: Locale) -> Verdict {
    var details: [String: Any] = ["api": "SFSpeechRecognizer", "system": systemName()]
    let dictation = dictationState()
    details["dictation"] = dictation
    if fixtureDictation != nil { details["dictation_source"] = "fixture" }
    let status = SFSpeechRecognizer.authorizationStatus()
    details["authorization"] = authorizationName(status)
    guard let recognizer = SFSpeechRecognizer(locale: locale) else {
        return Verdict(available: false, reason: "no recognizer for \(locale.identifier)", details: details, gap: "language_unsupported")
    }
    details["is_available"] = recognizer.isAvailable
    details["supports_on_device"] = recognizer.supportsOnDeviceRecognition
    if dictation == "off" {
        return Verdict(available: false, reason: "system Dictation is turned off, so this recognizer cannot run; no setting is changed here", details: details, gap: "dictation_off")
    }
    if status != .authorized {
        return Verdict(available: false, reason: "this program is not allowed to use speech recognition (\(authorizationName(status))); it never asks", details: details, gap: "not_authorized")
    }
    if !recognizer.isAvailable {
        return Verdict(available: false, reason: "the recognizer is not available now", details: details, gap: "recognizer_unavailable")
    }
    if !recognizer.supportsOnDeviceRecognition {
        return Verdict(available: false, reason: "no on-device model for \(locale.identifier); the server route is not used", details: details, gap: "no_on_device_model")
    }
    return Verdict(available: true, reason: "allowed, on-device model present", details: details)
}

func sfspeechRun(_ locale: Locale, _ paths: [String]) {
    let verdict = sfspeechVerdict(locale)
    guard verdict.available, let recognizer = SFSpeechRecognizer(locale: locale) else {
        emit(["type": "unavailable", "reason": verdict.reason])
        return
    }
    recognizer.queue = OperationQueue()
    emit(["type": "header", "engine": "apple-sfspeech", "version": systemName(), "provenance": "native", "load_ms": 0.0])
    for (index, path) in paths.enumerated() {
        let done = DispatchSemaphore(value: 0)
        let lock = NSLock()
        var first: Double? = nil
        var partials = 0
        var text = ""
        var failure: String? = nil
        var finished = false
        let began = nowMs()
        let request = SFSpeechURLRecognitionRequest(url: URL(fileURLWithPath: path))
        request.requiresOnDeviceRecognition = true
        request.shouldReportPartialResults = true
        let task = recognizer.recognitionTask(with: request) { result, error in
            lock.lock()
            defer { lock.unlock() }
            if finished { return }
            if let result = result {
                if first == nil { first = nowMs() - began }
                if result.isFinal {
                    text = result.bestTranscription.formattedString
                    finished = true
                    done.signal()
                    return
                }
                partials += 1
            }
            if let error = error {
                failure = error.localizedDescription
                finished = true
                done.signal()
            }
        }
        if done.wait(timeout: .now() + 90) == .timedOut {
            task.cancel()
            lock.lock()
            if !finished { failure = "no answer in 90 seconds"; finished = true }
            lock.unlock()
        }
        let took = nowMs() - began
        lock.lock()
        var line: [String: Any] = [
            "type": "sample", "index": index, "status": failure == nil ? "ok" : "error", "text": failure == nil ? text : "",
            "final_ms": took, "partials": partials,
        ]
        if let first = first { line["first_partial_ms"] = first }
        if let failure = failure { line["error"] = failure }
        lock.unlock()
        emit(line)
    }
}

// MARK: SpeechAnalyzer

@available(macOS 26.0, *)
func analyzerVerdict(_ locale: Locale) async -> (Verdict, Locale?) {
    var details: [String: Any] = ["api": "SpeechAnalyzer", "system": systemName()]
    guard SpeechTranscriber.isAvailable else {
        return (Verdict(available: false, reason: "SpeechTranscriber is not available on this device", details: details, gap: "device_unsupported"), nil)
    }
    let installed = await SpeechTranscriber.installedLocales.map { $0.identifier }
    details["installed_locales"] = installed
    let supportedList = await SpeechTranscriber.supportedLocales
    details["supported_locales"] = supportedList.map { $0.identifier }.sorted()
    guard let supported = await SpeechTranscriber.supportedLocale(equivalentTo: locale),
        supportedList.contains(where: { $0.identifier == supported.identifier })
    else {
        return (Verdict(available: false, reason: "SpeechTranscriber does not support \(locale.identifier) on this system", details: details, gap: "language_unsupported"), nil)
    }
    details["locale"] = supported.identifier
    let probe = SpeechTranscriber(locale: supported, preset: .progressiveTranscription)
    let status = await AssetInventory.status(forModules: [probe])
    details["asset_status"] = "\(status)"
    if status != .installed {
        return (Verdict(available: false, reason: "the language asset for \(supported.identifier) is \(status); it is never downloaded here", details: details, gap: "asset_missing"), supported)
    }
    return (Verdict(available: true, reason: "language asset installed", details: details), supported)
}

@available(macOS 26.0, *)
func analyzerRun(_ locale: Locale, _ paths: [String]) async {
    let (verdict, supported) = await analyzerVerdict(locale)
    guard verdict.available, let supported = supported else {
        emit(["type": "unavailable", "reason": verdict.reason])
        return
    }
    let loadBegan = nowMs()
    do {
        let warm = SpeechTranscriber(locale: supported, preset: .progressiveTranscription)
        let analyzer = SpeechAnalyzer(modules: [warm])
        try await analyzer.prepareToAnalyze(in: nil)
        await analyzer.cancelAndFinishNow()
    } catch {
        emit(["type": "unavailable", "reason": "the engine did not get ready: \(error.localizedDescription)"])
        return
    }
    emit(["type": "header", "engine": "apple-speechanalyzer", "version": systemName(), "provenance": "native", "load_ms": nowMs() - loadBegan])
    for (index, path) in paths.enumerated() {
        let began = nowMs()
        var line: [String: Any] = ["type": "sample", "index": index]
        do {
            let transcriber = SpeechTranscriber(locale: supported, preset: .progressiveTranscription)
            let analyzer = SpeechAnalyzer(modules: [transcriber])
            let collector = Task { () -> (String, Double?, Int) in
                var finalText = ""
                var first: Double? = nil
                var partials = 0
                for try await result in transcriber.results {
                    if first == nil { first = nowMs() - began }
                    if result.isFinal {
                        finalText += String(result.text.characters)
                    } else {
                        partials += 1
                    }
                }
                return (finalText, first, partials)
            }
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
            if let last = try await analyzer.analyzeSequence(from: file) {
                try await analyzer.finalizeAndFinish(through: last)
            } else {
                await analyzer.cancelAndFinishNow()
            }
            let (text, first, partials) = try await collector.value
            line["status"] = "ok"
            line["text"] = text.trimmingCharacters(in: .whitespacesAndNewlines)
            line["partials"] = partials
            if let first = first { line["first_partial_ms"] = first }
        } catch {
            line["status"] = "error"
            line["text"] = ""
            line["partials"] = 0
            line["error"] = error.localizedDescription
        }
        line["final_ms"] = nowMs() - began
        emit(line)
    }
}

// MARK: entry

@main
struct Helper {
    static func main() async {
        var args = Array(CommandLine.arguments.dropFirst())
        var command = ""
        var api = "auto"
        var lang = "en"
        var list = ""
        while !args.isEmpty {
            let item = args.removeFirst()
            if item.hasPrefix("--") {
                let value = args.isEmpty ? "" : args.removeFirst()
                switch item {
                case "--api": api = value
                case "--lang": lang = value
                case "--list": list = value
                case "--fixture-dictation": fixtureDictation = (value == "on" || value == "off") ? value : nil
                default: break
                }
            } else if command.isEmpty {
                command = item
            }
        }
        guard !command.isEmpty else {
            FileHandle.standardError.write(Data("usage: builtin_mac [--api analyzer|sfspeech] probe|run --lang ru|en [--list FILE] [--fixture-dictation on|off]\n".utf8))
            exit(2)
        }
        let locale = localeFor(lang)
        if api == "auto" {
            if #available(macOS 26.0, *) { api = "analyzer" } else { api = "sfspeech" }
        }
        let paths: [String] = list.isEmpty ? [] : ((try? String(contentsOfFile: list, encoding: .utf8)) ?? "").split(separator: "\n").map(String.init)
        switch (command, api) {
        case ("probe", "sfspeech"):
            emit(probeLine("apple-sfspeech", sfspeechVerdict(locale)))
        case ("probe", "analyzer"):
            if #available(macOS 26.0, *) {
                let (verdict, _) = await analyzerVerdict(locale)
                emit(probeLine("apple-speechanalyzer", verdict))
            } else {
                emit(["type": "probe", "engine": "apple-speechanalyzer", "available": false, "reason": "needs macOS 26 or later", "gap": "needs_newer_system", "details": ["system": systemName()]])
            }
        case ("run", "sfspeech"):
            sfspeechRun(locale, paths)
        case ("run", "analyzer"):
            if #available(macOS 26.0, *) {
                await analyzerRun(locale, paths)
            } else {
                emit(["type": "unavailable", "reason": "needs macOS 26 or later"])
            }
        default:
            FileHandle.standardError.write(Data("unknown command or api\n".utf8))
            exit(2)
        }
    }
}
