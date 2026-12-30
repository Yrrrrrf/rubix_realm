#!/usr/bin/env bash
# Exercise CPAL on a private PipeWire server, with no hardware session manager.
set -euo pipefail
cd "$(dirname "$0")/../../.."
cargo test --locked -p gwa-sonar --lib --no-run

sandbox=$(mktemp -d)
pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    wait || true
    rm -rf -- "$sandbox"
}
trap cleanup EXIT
export XDG_RUNTIME_DIR="$sandbox" PIPEWIRE_RUNTIME_DIR="$sandbox"
export XDG_STATE_HOME="$sandbox" XDG_CONFIG_HOME="$sandbox"
export PIPEWIRE_REMOTE=pipewire-0 PULSE_SERVER="unix:$sandbox/pulse/native" PULSE_RUNTIME_PATH="$sandbox/pulse"
export ALSA_CONFIG_PATH=/dev/null DBUS_SESSION_BUS_ADDRESS="unix:path=$sandbox/bus"
mkdir -p "$sandbox/pipewire/pipewire-pulse.conf.d"
cat > "$sandbox/pipewire/pipewire-pulse.conf.d/sonar.conf" <<'CONFIG'
pulse.cmd = [
    { cmd = "load-module" args = "module-null-sink sink_name=SonarLab sink_properties=device.description=SonarLab rate=48000 channels=2" }
]
CONFIG
wait_for_socket() {
    for ((i=0; i<100; i++)); do
        if [[ -S "$1" ]]; then return 0; fi
        sleep 0.05
    done
    cat "$sandbox"/*.log >&2
    exit 1
}
pipewire >"$sandbox/daemon.log" 2>&1 & pids+=("$!")
wait_for_socket "$sandbox/pipewire-0"
wireplumber --profile=policy >"$sandbox/policy.log" 2>&1 & pids+=("$!")
pipewire-pulse >"$sandbox/pulse.log" 2>&1 & pids+=("$!")
wait_for_socket "$sandbox/pulse/native"
sleep 0.8
timeout 30 cargo test --locked -p gwa-sonar --lib virtual_audio_round_trip -- --ignored
