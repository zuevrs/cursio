# Security

If you find a security problem in Cursio, tell the author in private. Do not open a public issue for it.

Use GitHub's private vulnerability reporting: open the Security tab of this repository and press **Report a vulnerability**. Please write what you saw, the steps to repeat it, and the version that `cursio --version` prints.

Cursio is an alpha and one person's project. Only the latest release gets fixes, and no time to answer is promised.

What counts as a security problem for this program: Cursio starts programs and agents on your machine, reads the agents' own session files, and talks to a session server on another computer over ssh. A way to make it run what you did not ask for, to read what it should not, or to send your data somewhere else is a security problem. Anything else is a fault for the [Issues page](https://github.com/cursio-dev/cursio/issues).
