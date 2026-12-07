# Signed checksums

Every release publishes `SHA256SUMS`, a list with the SHA-256 of each file of the release. A checksum next to a file only shows that the file came
whole: whoever can replace a file of a release can replace its checksum as well. So the list itself is signed, and a build of Cursio checks the
signature before it believes a line of the list.

* The signature is `SHA256SUMS.sig`, made by OpenSSH (`ssh-keygen -Y sign`) with an Ed25519 key, in the namespace `cursio-release`.
* The public key is `cursio-release.pub` in this folder. It is put into the program when the program is built. The private key is not in
  this repository, and nothing in the program reads or makes one.
* `signed-from` names the first version whose release must carry a signature. From that version on an update with no signature is refused. Releases
  before it have none; the updater still takes them, and says in plain words that they are not signed.

## Check a release by hand

With the two files of a release (`SHA256SUMS` and `SHA256SUMS.sig`) and `cursio-release.pub` from this folder:

```sh
echo "release namespaces=\"cursio-release\" $(grep -v '^#' cursio-release.pub)" > allowed_signers
ssh-keygen -Y verify -f allowed_signers -I release -n cursio-release -s SHA256SUMS.sig < SHA256SUMS
shasum -a 256 -c SHA256SUMS --ignore-missing
```

The first command makes a file that names the one key to trust. The second says `Good "cursio-release" signature for release` when the list is the one that was
signed. The third compares the files you downloaded with the list.

## The program that runs

The list holds one line more than the files of the release: the SHA-256 of the program that is inside the file, under the name that says where it
stands there, `Cursio.app/Contents/MacOS/cursio` for the disk image and `VERSION/cursio.exe` for the zip of Windows. A build that holds the key asks for
the list once, when it is the newest release, checks the signature and looks for that line, and the About page says whether its own program has that
checksum (**Official build**). A list with no such line says nothing of the program, and the page says that the build was not checked.

The line is made from the file of the release, after everything else is done to it:

```sh
hdiutil attach -readonly -nobrowse -mountpoint /tmp/cursio-image Cursio-VERSION-arm64.dmg
(cd /tmp/cursio-image && shasum -a 256 Cursio.app/Contents/MacOS/cursio) >> SHA256SUMS
hdiutil detach /tmp/cursio-image
```

## Sign a release

The list is signed before the release is published, with the private key of whoever publishes it, and after the line of the program is in it:

```sh
ssh-keygen -Y sign -f PATH_TO_THE_PRIVATE_KEY -n cursio-release SHA256SUMS
```

That writes `SHA256SUMS.sig`; it is attached to the release beside the list. The list is signed as it is, byte for byte: a list that is changed
afterwards no longer matches its signature.

## Put the key into the program

Make the key once with `ssh-keygen -t ed25519`, keep the private file where only its owner can read it, and paste the one line of the `.pub` file into
`cursio-release.pub` below its comments. The next build holds that key. A key that is lost or exposed is replaced the same way, and releases
signed with the old one are no longer taken by builds that hold the new one.
