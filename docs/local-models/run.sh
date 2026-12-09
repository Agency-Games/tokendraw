#!/bin/sh
# Usage: run.sh MODEL.gguf ALIAS CORPUS OUT_DIR, OUT_DIR not existing yet
#
# Measures one model on llama-server for docs/local-models.md: GPU board
# power of one NVIDIA GPU, 60 s idle with no model loaded, then
# measure.py. GPU is the GPU's index as nvidia-smi gives it (default 0);
# LLAMA_SERVER names the llama-server binary (default: llama-server);
# PORT its port (default 18080).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
model=$1 alias=$2 corpus=$3 out=$4
port=${PORT:-18080}
gpu=${GPU:-0}
mkdir "$out"
date +%z > "$out/power.tz"
nvidia-smi -i "$gpu" --query-gpu=timestamp,power.draw,power.draw.instant \
    --format=csv -lms 100 > "$out/power.csv" &
smi=$!
date +%s.%N > "$out/idle_unloaded.start"; sleep 60; date +%s.%N > "$out/idle_unloaded.end"
CUDA_DEVICE_ORDER=PCI_BUS_ID CUDA_VISIBLE_DEVICES=$gpu "${LLAMA_SERVER:-llama-server}" -m "$model" --alias "$alias" -c 32768 -np 1 -ngl 99 -fa on --jinja \
    --host 127.0.0.1 --port "$port" > "$out/server.log" 2>&1 &
server=$!
until curl -sf "http://127.0.0.1:$port/health" > /dev/null; do sleep 1; done
CORPUS=$corpus PORT=$port python3 -I "$here/measure.py" "$out"
kill "$server" "$smi"
