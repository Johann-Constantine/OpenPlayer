# Stage 4.4 processing planner

## From intent to an admitted graph

1. Simple Video settings store a typed intent with the existing global or file profile. Performance favors 180p CPU work, low search cost and a 120 Hz ceiling. Balanced uses adaptive CPU sizing, a 180 Hz ceiling and 50% GPU estimation. Quality can use a calibrated 360p ceiling. Maximum can raise the display cap to 240 Hz and select expensive search. Battery favors Performance. Auto content selects low-bitrate treatment by small frame height, otherwise Original. It does not classify genres.
2. Advanced edits detach automatic intent for that profile. Changing a Simple option re-enters automatic planning. Original, bypass, safe mode and exclusive mode retain their distinct meanings. Separate display overrides apply to decoder and output. Reset those via Video output and GPU preferences via Hardware.
3. `Hardware::plan` resolves source HDR, display readiness, compatibility decoding and base scaler. `Runtime::apply_profile` supplies the actual renderer, memory, refresh and battery evidence to `Guard::plan`. `planner.rs` tries native display Motion for suitable managed requests, then fixed-rate alternatives. Fixed custom FPS must fit the display. Display Motion requires a matching custom target, and runs at the display clock for Smooth or Very Smooth. Selecting either on the same screen can therefore yield the same rate.
4. `providers.rs` negotiates one pre-render graph against decoded format, cadence, source transfer, interlacing, decoder, fitted size and engine controls. Eligible AMD 2× can remain direct. Software decoding avoids a GPU download for CPU processing. Explicit direct decode can incur a single download. Ten-bit SDR can lose precision in FFmpeg Motion. External engines stay opt-in. Unsupported HDR or a missing plugin does not trigger invented output.
5. The guard admits compatible shaders after reserving processing memory. GPU Motion may follow an admitted renderer path. Simple gives Motion priority over requested SDR conversion and explains the conflict. Advanced exposes supported stacks. See the [matrix](STAGE_4_4_COMPATIBILITY_MATRIX.md).

## Changes and recovery

An IPC ticket and media generation scope results. Validate typed options and effect conflicts before replacing the guard. Keep a prior guard during a blocked immediate request, check it against current safety evidence and show the reason for the hold. Allow transitions that need decoder negotiation. Stage managed shader reads and validate the fixed VapourSynth script before deleting the previous filter. Refuse to take ownership of an unknown filter graph.

Verify option readback, owned filter labels, output geometry, transfer, pass evidence and cadence where applicable. Failed replacement can restore a compatible previous profile, including a rate change on the same qualified Motion input. Explicit disable, loss of HDR and software fallback constrain restoration. The final fallback is software SDR. Requests are deduplicated and missed deadlines trigger bounded reduction or shutdown. A failed managed GPU attempt can fall back to real fixed-rate interpolation. Retry resets admission.

libmpv has no atomic batch spanning decode, video filters and presentation. This is compensating recovery. Delayed negotiation failures, source transitions and device loss may stop effects or require a reload. A previously working arbitrary graph cannot always be replayed. Latency estimates use frame deadlines and lookahead. There is no general cost optimizer, arbitrary surface sharing or independent decoder-device rebinding.

## Diagnostics

Simple shows an action such as Manage optional components, Retry, Use alternative or Cancel. Expand Processing details for the route, intermediate geometry, reason, graph order and reported error. Advanced shows the requested and effective graph, timing, memory and renderer evidence. Some backends provide only a reason string. OpenPlayer cannot supply a numeric driver error or infer every internal conversion from that string.
