# Privacy and trust

Creating or joining is the network opt-in. Opening the drawer, ordinary local playback and the file scanner do not contact a Watch Together service. No user account, registration, room listing, advertising or telemetry is involved. Existing explicit stream and installer downloads are separate.

Treat the code and QR as passwords. They include the host’s ephemeral key, routes (which can expose LAN and public addresses) and admission secret. Share through a trusted private channel. Clipboard history, screenshots and recipients can retain them. Rotate or revoke to block new use. Removal blocks that session identity. An attacker can generate another identity, so keep approval on and rotate after removal. Names are self-asserted. Verify the other person separately when necessary. There is no independent short PIN or account recovery.

QUIC authenticates endpoint keys and encrypts the stream. Direct peers can learn network addresses. Public iroh relays may observe endpoint identities, IPs, volume and timing. A host receives each guest's proof, selected display name, state, commands and timing information. Other admitted peers see the roster, statuses and actions. They do not receive guest proofs. The host sends embedded subtitle track metadata to matching guests. External subtitle paths and subtitle text never enter this protocol.

Each room generates an independent random BLAKE3 key. The verifier streams the selected video in 1 MiB blocks and compares a keyed digest, duration and nominal frame rate. A participant who has the key and candidate files can test guesses. This is compatibility checking between trusted viewers, not a proof of ownership. A dishonest client can lie about readiness. Do not join an untrusted room or open unrelated private media in a session.

There are no remote fields for a URL, filesystem operation, shell command, component install, raw mpv arguments, GPU setting, audio device or history. A request for replacement requires a local selection. Local history preferences apply independently. Session data is memory-only. Close or leave to release the endpoint and file guard.
