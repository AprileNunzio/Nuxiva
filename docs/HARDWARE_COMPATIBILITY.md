# Hardware compatibility and performance matrix

Community-reported results for Nuxiva on real machines. Every row must come from a real run: run `sudo bash install.sh --check`, use Nuxiva for a while and report what you measured. Estimates, vendor figures and guesses are not accepted.

No verified results have been reported yet. The rows below are placeholders from the issue and must be replaced with real measurements.

## How to add a row

1. Run `sudo bash install.sh --check` and keep its output.
2. Fill one row per device and profile. Write `not tested` for anything you did not try.
3. Open a pull request that adds the row and one changelog file as described in [CONTRIBUTING.md](../CONTRIBUTING.md).
4. Do not include serial numbers, MAC addresses, IP addresses, hostnames or tokens.

## Matrix

The table uses the columns suggested in the issue: Device / Profile, OS & Architecture, Recommended Ollama model, Voice & Vision status (wake word, STT/TTS latency, face recognition, NVR) and Notes & tips (remote Ollama node, swap/NVMe notes). The rows below list the common device profiles from the issue; no row is verified yet, so every value is a placeholder from the issue and must be replaced with real measurements.

| Device / Profile | OS & Architecture | Recommended Ollama model | Voice & Vision status | Notes & tips |
| :--- | :--- | :--- | :--- | :--- |
| Intel N100 16GB | Debian 12, x86_64 | qwen2.5:3b | not tested | not tested |
| Raspberry Pi 5 8GB | Debian 12, arm64 | qwen2.5:3b | not tested | not tested |
| ThinkCentre Tiny | Debian 12, x86_64 | granite3.3:2b | not tested | not tested |
| Jetson Orin Nano | Ubuntu 22.04, arm64 | granite3.3:2b | not tested | not tested |
| RTX 3060 12GB | Ubuntu 24.04, x86_64 | llama3.1:8b | not tested | not tested |
| RTX 4090 | Ubuntu 24.04, x86_64 | llama3.1:8b | not tested | not tested |
| Proxmox VM | Debian 12, x86_64 | llama3.1:8b | not tested | not tested |
