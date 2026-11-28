# Opções do SDL3 para o Pi, entregues ao cmake do sdl3-sys pela variável
# CMAKE_TOOLCHAIN_FILE (ver scripts/build-pi.sh). O RetroMachine_OS roda direto
# no KMS, sem desktop: X11 e Wayland ficam de fora (o libegl-dev do Debian
# puxa headers de X11 e o SDL3 tentaria o backend X11 pela metade).
set(SDL_X11 OFF CACHE BOOL "" FORCE)
set(SDL_WAYLAND OFF CACHE BOOL "" FORCE)
set(SDL_KMSDRM ON CACHE BOOL "" FORCE)
set(SDL_OPENGLES ON CACHE BOOL "" FORCE)
set(SDL_OPENGL OFF CACHE BOOL "" FORCE)
set(SDL_VULKAN OFF CACHE BOOL "" FORCE)
set(SDL_ALSA ON CACHE BOOL "" FORCE)
set(SDL_PULSEAUDIO OFF CACHE BOOL "" FORCE)
set(SDL_PIPEWIRE OFF CACHE BOOL "" FORCE)
set(SDL_JACK OFF CACHE BOOL "" FORCE)
# Build sem X11/Wayland é de propósito (só KMS): o SDL3 pede esta confirmação.
set(SDL_UNIX_CONSOLE_BUILD ON CACHE BOOL "" FORCE)
