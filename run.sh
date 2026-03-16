#!/bin/bash
export LD_LIBRARY_PATH=/home/egama/桌面/whisper.cpp/build/src:/home/egama/桌面/whisper.cpp/build/ggml/src
export WHISPER_LOG=error
exec /home/egama/桌面/voice-input/target/release/voice_input 2>/dev/null
