# Room chat and reactions

Chat lives inside Watch Together. After admission, type a message or choose a reaction. Messages are plain text with direction-aware rendering and local time display. The bell opts into short on-video previews. Mute a participant locally, or use Clear here to hide earlier messages. A participant can still keep copies. The last 80 messages are available to newly admitted members during the session. No account, local history database or microphone access is used. Keep invitations and personal data out of chat.

A second bidirectional QUIC stream family carries feed updates. The host assigns sequence numbers, timestamps and the admitted name. Guests ask for up to ten newer messages per poll, around every 550 ms while connected. Only one outgoing message can be pending. The host enforces at least 600 ms between messages from a participant and 480 UTF-8 bytes per message. Controls, angle brackets and bidi overrides are rejected. Media transport, timing messages and the social feed are separate. A lost reply can lose a post, and unread activity can coalesce. There is no delivery receipt or end-to-end secrecy from the host.

Tests cover approval, multilingual text, throttling, stream revocation and drawer actions. Test rapid joins, mute, reactions and rejoining across networks separately. See [streaming](STAGE_5_1_STREAMING.md).

## Deferred interoperability

No voice or browser client is shipped. [WebRTC](https://www.w3.org/TR/webrtc/) supplies encrypted media, browser-compatible ICE, Opus support and device consent. The native iroh protocol and browser WebRTC are not interchangeable. A browser implementation needs authenticated signaling, explicit permission to use any STUN or TURN service, compatible codecs and a trustworthy secure origin. The loopback mpv bridge is private and must never become a browser invitation. A voice pilot needs microphone selection, visible mute and push-to-talk, echo cancellation and headset testing before access to the microphone is appropriate.
