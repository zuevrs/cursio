//! What the tests of the signature are given: two keys made for the tests alone (the private halves were thrown away the moment the signatures were made; nothing of the real key is
//! here), a list of sums in the form of a release's, and four signatures that `ssh-keygen -Y sign` of OpenSSH 9.9 made of it: by the first key in the namespace of the releases (hashed
//! with SHA-512, which is what it does unless it is told otherwise, and with SHA-256), by the second key, and by the first key in the namespace `git`.

pub(crate) const KEY_ONE: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAUPuSobz2cfdmhG7yjTY5FX/kUALW2Lpm2mHpB3rFu9 throwaway k1";
pub(crate) const KEY_TWO: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIfbcbxHPIP4Br64ZZpN+yukuKcpfbv4csLTURjmEPs5 throwaway k2";
pub(crate) const FINGERPRINT_ONE: &str = "SHA256:Y74HetiWwMGgNsujSzPGziG1bo4JCju+DX50BPs3BE8";
pub(crate) const LIST: &str = r"cdfb06a2e3f8d1c5b1f2a7a6f5ae0c0a8e9f7d6c5b4a39281706f5e4d3c2b1a0  Cursio-9.9.9-arm64.dmg
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
f00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dface  Cursio.app/Contents/MacOS/cursio
";
pub(crate) const SIG_SHA512: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBQ+5KhvPZx92aEbvKNNjkVf+RQ
AtbYumbaYekHesW70AAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABA8bnXrQu9RsAd4XCiUmKzeAafIHxuG2PPxAa/n1il6xeXTUE1qJ
5tsjQUVigz/M2/gIHTzfRVKERRLFGGlJM2Dw==
-----END SSH SIGNATURE-----
";
pub(crate) const SIG_SHA256: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBQ+5KhvPZx92aEbvKNNjkVf+RQ
AtbYumbaYekHesW70AAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTI1NgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAZZ1nXVhD9L/PsLaiv+ZKFiIrvYWEMcqNSf2oBGe7xmEhczich8
rYJi+/SBbqV0NVft8YlR+Qwv8s0qT+S8MOCg==
-----END SSH SIGNATURE-----
";
pub(crate) const SIG_OTHER_KEY: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgh9txvEc8g/gGvrhlmk37K6S4py
l9u/hywtNRGOYQ+zkAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAn5I8Ly9zmPjtcD/YZv4FBpUeiMbGmvpgv8zzf6t9iH8Y5e9C6a
JJ5cdxv2W9Zt8ZHkD1vrvqWj9DkOhEh4nrDw==
-----END SSH SIGNATURE-----
";
pub(crate) const SIG_OTHER_NAMESPACE: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBQ+5KhvPZx92aEbvKNNjkVf+RQ
AtbYumbaYekHesW70AAAADZ2l0AAAAAAAAAAZzaGE1MTIAAABTAAAAC3NzaC1lZDI1NTE5
AAAAQLhQhAFMAvhdqS6A9xainqln5D0Nr7YKSf4yc1nL0l8Oxhs1L6VT6zVj4vSccFzo7G
zvEgaJ7SN1W4aJ3L0pHAs=
-----END SSH SIGNATURE-----
";

// ---- the lists that the download tests serve: the dmg of 9.9.9 whose bytes are `abc`, signed by a key of their own ----

pub(crate) const DL_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIARvtv5U0Y861KBZPkUyrsHPe5PHXJCExUEE1gZaZSDE throwaway a";
pub(crate) const DL_OTHER_KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKJ8cTMig1uLqV0frYMIbvjNWFoOxbSxgyTaeNRkU7QZ throwaway b";
pub(crate) const DL_LIST: &str = r"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio-9.9.9-arm64.dmg
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio.app/Contents/MacOS/cursio
";
pub(crate) const DL_LIST_SIG: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBG+2/lTRjzrUoFk+RTKuwc97k8
dckITFQQTWBlplIMQAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABA/RG5+/2zAhHMpIb3zIR8xYwPct9LmyFqC/gNzuQNDrBzBd6RFv
wyZ+5alms5TcUn67jgX6PRmRXcbPC6QqMBCQ==
-----END SSH SIGNATURE-----
";
pub(crate) const DL_LIST_WRONG_SUM: &str = r"f00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dface  Cursio-9.9.9-arm64.dmg
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio.app/Contents/MacOS/cursio
";
pub(crate) const DL_LIST_WRONG_SUM_SIG: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBG+2/lTRjzrUoFk+RTKuwc97k8
dckITFQQTWBlplIMQAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAFKZAOa1sahy1dWf8vKsuTpI76LDorFqqljztf6RI4Jhjcsp77a
P8lvsX9b4S5HV5KWa1NKX26ZCtgN1d7BDkBw==
-----END SSH SIGNATURE-----
";
pub(crate) const DL_LIST_NO_DMG: &str = r"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio.app/Contents/MacOS/cursio
";
pub(crate) const DL_LIST_NO_DMG_SIG: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBG+2/lTRjzrUoFk+RTKuwc97k8
dckITFQQTWBlplIMQAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAfxAjXj7XFvjrTWiF4YkX68ynasUtGqFlHh1PTQGp6guFVyjUnL
Hwk0pvd1upDL4GYVivvDdK85TPRb24R3IADw==
-----END SSH SIGNATURE-----
";
pub(crate) const DL_LIST_NO_PROGRAM: &str = r"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio-9.9.9-arm64.dmg
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
";
pub(crate) const DL_LIST_NO_PROGRAM_SIG: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBG+2/lTRjzrUoFk+RTKuwc97k8
dckITFQQTWBlplIMQAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAGb4eZMAA7UPgXTGABBdgh6XDWBk8P2L0876CW2s6fiHsYIsnO7
G7rvj1UVT5urPoV9+UJRnTVAS8yf6L1EbDDw==
-----END SSH SIGNATURE-----
";
pub(crate) const DL_LIST_OTHER_PROGRAM: &str = r"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Cursio-9.9.9-arm64.dmg
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  THIRD-PARTY-LICENSES.txt
f00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dfacef00dface  Cursio.app/Contents/MacOS/cursio
";
pub(crate) const DL_LIST_OTHER_PROGRAM_SIG: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgBG+2/lTRjzrUoFk+RTKuwc97k8
dckITFQQTWBlplIMQAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAVQcl/WTK1h3TgO3Vtk+t+zQHmQXS5GImO33cPB5YscZAff+/ck
EqiDMbfqA8MtYRJSSKhbyFS8pIAipb7+oxBA==
-----END SSH SIGNATURE-----
";
pub(crate) const DL_LIST_SIG_BY_OTHER_KEY: &str = r"-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgonxxMyKDW4upXR+tgwhu+M1YWg
7FtLGDJNp41GRTtBkAAAAOY3Vyc2lvLXJlbGVhc2UAAAAAAAAABnNoYTUxMgAAAFMAAAAL
c3NoLWVkMjU1MTkAAABAHOnCEJ4lDQOcBCtaXNtPILGMBZsRN3F30OOHdiALyeyrQnPf1M
Gd2vsfC41zQMk848nTu/yEF9jwSGVSH0fJCg==
-----END SSH SIGNATURE-----
";
