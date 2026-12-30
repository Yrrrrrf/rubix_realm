# Sonar

Launch the desktop console with `just run sonar` or `cargo run --locked -p gwa-sonar`. The app uses the local [Sonar](https://github.com/Yrrrrrf/sonar) library and its [dtp](https://github.com/Yrrrrrf/dtp) dependency. Keep the three repositories side by side.

```text
rust/
├── rubix_realm/apps/sonar/    GPUI console (gwa-sonar)
├── sonar/                     Acoustic modem (0.0.6)
└── dtp/                       Framing and error control (0.2.0)
```

The development shell includes ALSA for CPAL on Linux. The app needs no installed Sonar executable.

## Try a silent round trip

1. Start in **Simulate**. Press Enter or click **Run test** to watch a silent round trip at 300 baud. A match means the received bytes are identical to the message.
2. Click **Loop** to repeat. Change the text or noise while it runs. Edits take effect on the next pass. Click **Stop** or press Esc to finish.
3. Try **Compare modems** for a quick comparison without waiting for playback. FSK and DBPSK get the same message, noise sequence and error settings.
4. Select **Inspect bytes** after a run. Click a hexadecimal byte to see its clean serial waveform, including start and stop bits. **Last trace** returns to the received signal. Try **Hamming** or **3 copies** to see how correction affects airtime.

## Read the live display

The scope updates about 30 times per second during tests, playback and listening. The frequency history scrolls left, with the newest signal at the right. Brighter colors indicate stronger energy. Look for FSK tones around 1.2 and 2.4 kHz. DBPSK changes phase on a single 1.2 kHz carrier.

**Signal lock** means the modem is following a transmission. The byte count includes framing. Check the session for complete messages that passed validation. **View ×** scales only the displayed waveform. Peak level is measured before this visual gain.

**Reuse** puts a message back in the editor. The session keeps up to 100 entries in memory and shows the latest six while streaming. Stop to see the full log.

## Send between devices

Choose **Live audio** on both computers. Match the modulation, CRC and correction settings. Use **CLI defaults** for FSK at 300 baud with CRC-16 and no correction. Select **Refresh devices** to list available inputs and outputs or use the system defaults.

1. Click **Start listening** on the receiver. Wait for the microphone to settle and the scope to show **Searching**.
2. On the sender, start at low volume and click **Send once**. A played frame has no delivery acknowledgement. Check the receiving session.
3. While listening, type a reply and click **Send & resume**. Sonar pauses the microphone, plays the reply once, then resumes listening. Take turns since messages sent during playback can be missed.
4. Click **Stop** or press Esc to cancel playback, a queued reply or automatic resumption. Stop before changing link settings.

To use the original CLI as the second endpoint, run one command from the Sonar checkout.

```sh
cargo run --locked --                # receive
cargo run --locked -- "Hello Sonar"   # send
```

Messages are audible, unencrypted and limited to 255 UTF-8 bytes. Use non-sensitive test text. The app opens the microphone only when listening. It displays recent samples and does not save audio.

## Verification

- `cargo test --locked -p gwa-sonar` runs codec and GPUI interaction tests without audio hardware.
- `cargo test --locked -p gwa-sonar --lib capture_sonar -- --ignored` renders the byte preview, completed trace and live standby view to the system temporary directory using GPUI's headless renderer.
- `apps/sonar/scripts/test-virtual-audio.sh` tests the playback and capture path on Linux with PipeWire, pipewire-pulse and WirePlumber 0.5. It creates a private virtual sink and decodes a test message from its monitor.
