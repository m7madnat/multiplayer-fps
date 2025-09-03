# Maze Wars (multiplayer-fps)

**Authors:** Jenan, Minna, Anwar, Jehan, Mohamed, Abd

## Overview

Maze Wars is a small multiplayer FPS game using UDP networking and ray-casting for 3D rendering. Players navigate a procedurally generated maze, compete to eliminate each other, and see all players on a static minimap. The project demonstrates real-time networking, server-authoritative movement, and cross-platform SDL2 graphics.

## Features

- Procedural maze generation with increasing difficulty
- Server-authoritative player movement and hit detection
- Real-time UDP networking (Hello/Welcome, Ping/Pong, Snapshots)
- 3D ray-cast rendering with wall occlusion (Z-buffer)
- Static minimap (you=green, others=red)
- Lobby system with auto-start
- Cross-platform support (Windows, macOS, Linux)

## Requirements

- Rust (stable toolchain)
- SDL2
- SDL2_image
- SDL2_ttf

### Installing SDL2 Libraries

- **Windows:** Install via [vcpkg](https://github.com/microsoft/vcpkg)
- **macOS:**  
  ```sh
  brew install sdl2 sdl2_image sdl2_ttf
  ```
- **Debian/Ubuntu:**  
  ```sh
  sudo apt-get install -y libsdl2-dev libsdl2-image-dev libsdl2-ttf-dev
  ```

## How to Build and Run

### 1. Clone the repository

```sh
git clone <repo-url>
cd maze_wars
```

### 2. Build the project

```sh
cargo build --release
```

### 3. Run the server

```sh
cargo run --release --bin server
```

You can configure the server using [maze_wars/server/config.yaml](maze_wars/server/config.yaml).

### 4. Run the client

```sh
cargo run -p client --release
```

Or use the Windows helper script:

```sh
./run.ps1
```

### 5. Connect and Play

- On launching the client, enter your player name and the server IP:Port (default: `127.0.0.1:40000`).
- Wait in the lobby until enough players join or the timer expires.
- Play and compete to win!

## Assets

Place your player and enemy sprites in [maze_wars/assets/](maze_wars/assets/). See [maze_wars/assets/README.txt](maze_wars/assets/README.txt) for details.

## Troubleshooting

- Ensure SDL2 libraries are installed and available in your system path.
- On Windows, use `run.ps1` to set up dependencies and run both server and client easily.
- For custom builds or library paths, edit [maze_wars/.cargo/config.toml](maze_wars/.cargo/config.toml).

## License

MIT

---

For more details, see the code in [maze_wars/client/](maze_wars/client/) and