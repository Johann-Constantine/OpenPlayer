# Using a room

1. Open a local video. Pause at your preferred starting point. Select the two-person icon in the header or **More → Watch Together**. The same command is in the right-click menu. The drawer leaves the timeline accessible.
2. Select **Create a room**. Enter a display name, optionally name the room and choose a limit from 2 to 16 including the host. Approval is on by default. The initial playback policy lets admitted viewers control the timeline. Select **Host only** to restrict it. Choose the expiry and connection mode before creating.
3. Share **Copy invitation**, **Copy room code** or the QR privately. The code is the secret. Generating a fresh code invalidates the old one. Revoke blocks new invitations until regeneration. Existing admitted members stay connected.
4. The other person selects **Join a room**, enters their name, pastes the code or full invitation, and selects **Join room**. The host opens Participants and chooses **Admit** or **Decline**. A viewer can open a video using **Select your video** or explicitly verify the one already open. Wait for verification. On mismatch select the exact same file. Remuxes and different encodes do not match.
5. Check that everyone is ready, then press Play. Close the drawer to hide the panel. The HUD still follows normal fullscreen and inactivity settings. Reopen Participants to check buffering, path, latency or requests. Connection details show estimated timing and retries on a guest.
6. **Leave room** cancels reconnect and returns to local controls. **Close room** ends the host session for everyone. There is no ownership transfer.

## Permissions

| Mode | Guest actions |
|---|---|
| Host only | Guests can select and verify their copy and change local preferences. |
| Everyone | Ready viewers can play, pause, seek and change speed. |
| Approval required | Requests wait for review in Participants. One pending proposal per viewer. |
| Custom | Expand a participant’s Permissions. Grant play/pause, seek, speed, replacement, admission and management individually. |

Replacement is by proposal. A guest verifies their new local copy, then proposes it. The host must select the same file locally. No remote path is opened. Management allows removal, policy changes and request decisions. Only the host may set permission masks, change authority mode, control invitations and close the room.

**Wait for everyone** coordinates a pause after sustained unavailability and releases it when all are ready, respecting deliberate pauses. **Continue playback** allows catch-up. **Host decision** reports a delay for manual intervention. Remove a departed participant if waiting is no longer appropriate.

Guests choose their own audio and subtitle languages by default. Enable **Follow host’s embedded subtitles and delay** to follow the host on matching tracks. A missing track keeps the local choice. Turn following off before choosing another translation.

## Beta 2 additions

Read [Direct Stream](STAGE_5_1_STREAMING.md) before sharing an original and [Room chat](STAGE_5_2_COMMUNICATION.md) before sending personal information. The matching-file instructions above describe normal sync.
