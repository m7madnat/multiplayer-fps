mod messages;
mod config;
// (no server network wrapper; using std::net::UdpSocket directly)
mod maze;    // ← NEW

use messages::*;
use common::{MOVE_SPEED, PLAYER_RADIUS, build_motion_vec, MoveInput, slide_move};
use config::ServerConfig;
// use network::Net; // not used currently
use rand::{Rng as _, SeedableRng};
use rand::rngs::StdRng;

use std::collections::HashMap;
use std::net::{ SocketAddr, UdpSocket };
use std::time::{ Duration, Instant };

#[derive(Default, Debug)]
struct PeerNet {
    next_seq: u32,
    last_recv_seq: u32,
    recv_mask: u32,
}

#[derive(Debug, Clone)]
struct ClientInfo {
    id: u32,
    last_input_seq: u32,
}

#[derive(Debug, Clone)]
struct ServerPlayer {
    id: u32,
    x: f32,
    y: f32,
    angle: f32,
    hp: u16,
    // Last known input state (for fixed-tick simulation)
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    aim_x: f32,
    aim_y: f32,
}

fn main() -> std::io::Result<()> {
    // 0) Prompt window to choose max players and maze difficulty (2=Easy, 3=Medium, 4=Hard)
    let (chosen_max_players, step_len, grid_size) = prompt_server_setup();

    // 1) Load configuration
    let mut cfg = ServerConfig::load_or_default("config.yaml");
    if chosen_max_players > 0 { cfg.max_players = chosen_max_players; }
    let level_seed: u64 = cfg.seed.unwrap_or_else(|| rand::rng().random::<u64>());
    let mut level_rng = StdRng::seed_from_u64(level_seed);

    println!(
        "[server] config: bind_addr={}, tick_hz={}, current_level={}, max_players={}",
        cfg.bind_addr,
        cfg.tick_hz,
        cfg.current_level,
        cfg.max_players
    );

    // 2) Bind UDP socket (non-blocking)
    let socket = UdpSocket::bind(&cfg.bind_addr)?;
    socket.set_nonblocking(true)?;
    println!("[server] listening on {}", &cfg.bind_addr);

    // 3) Prepare lobby state from config
    let levels = cfg.levels.clone();
    let current_level = cfg.current_level.clone();

    // 3.5) Generate maze once per server lifetime with chosen difficulty (step size)
    let grid = maze::generate_with_step(level_seed, grid_size as usize, grid_size as usize, step_len);
    let grid_bits = maze::pack_bits(&grid);

    // Players / addresses / reliability tracking
    let mut next_player_id: u32 = 1;
    let mut players: Vec<LobbyPlayer> = Vec::new();
    let mut by_addr: HashMap<SocketAddr, ClientInfo> = HashMap::new();
    let mut net_state: HashMap<SocketAddr, PeerNet> = HashMap::new();

    let mut states: HashMap<u32, ServerPlayer> = HashMap::new(); // ← NEW
    let mut last_broadcast = Instant::now(); // ← NEW
    let server_start = Instant::now(); // time base for headers
    let mut tick_counter: u32 = 0;
    let mut first_join_time: Option<Instant> = None; // when first player joined
    // (diagnostics removed per user request)

    // Fixed-tick simulation clock
    let sim_hz = cfg.tick_hz.max(1);
    let sim_dt = 1.0f32 / (sim_hz as f32);
    let mut last_sim = Instant::now();
    let mut sim_accum = 0.0f32;

    // Respect protocol packet limit
    let mut buf = [0u8; MAX_PACKET];

    loop {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                if n == 0 || n > MAX_PACKET {
                    continue;
                }

                // ملاحظة: unpack_header_and عندك قد يـpanic على بيانات تالفة (حسب نسختك من messages.rs)
                // هذا يحمي الحلقة من السقوط:
                let parsed = std::panic::catch_unwind(||
                    unpack_header_and::<ClientToServer>(&buf[..n])
                );
                let (hdr_in, msg) = match parsed {
                    Ok(tuple) => tuple,
                    Err(_) => {
                        eprintln!("[server] drop corrupt packet from {from}");
                        continue;
                    }
                };

                let peer = net_state.entry(from).or_default();
                update_recv_ack(peer, hdr_in.seq);

                match msg {
                    ClientToServer::Hello { name } => {
                        // enforce max_players
                        if
                            (players.len() as u32) >= cfg.max_players &&
                            !by_addr.contains_key(&from)
                        {
                            let hdr_out = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                            let pkt = pack_header_and(
                                &hdr_out,
                                &(ServerToClient::Welcome {
                                    player_id: 0,
                                    spawn_x: 1.5,
                                    spawn_y: 1.5,
                                    seed: level_seed,
                                })
                            );
                            let _ = socket.send_to(&pkt, from);
                            eprintln!("[server] refused Hello (server full): {}", from);
                            continue;
                        }

                        let pid = if let Some(c) = by_addr.get(&from) {
                            c.id
                        } else {
                            let id = next_player_id;
                            next_player_id += 1;
                            println!("[server] Hello from {} -> assign player_id={}", name, id);
                            by_addr.insert(from, ClientInfo { id, last_input_seq: 0 });
                            players.push(LobbyPlayer { id, name: name.clone() });
                            if first_join_time.is_none() { first_join_time = Some(Instant::now()); }
                            id
                        };

                        // spawn state for this player if not present (random open cell)
                        let (sx, sy) = maze::pick_random_spawn(&grid, &mut level_rng);
                        //let (sx, sy) = (1.5, 1.5);
                        states.entry(pid).or_insert(ServerPlayer {
                            id: pid,
                            x: sx,
                            y: sy,
                            angle: 0.0,
                            hp: 3,
                            up: false,
                            down: false,
                            left: false,
                            right: false,
                            aim_x: 1.0,
                            aim_y: 0.0,
                        });

                        // Send Maze first (one-time for this client)
                        let hdr_maze = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                        // Use actual generated grid dimensions
                        let maze_w = grid.get(0).map(|row| row.len()).unwrap_or(0) as u16;
                        let maze_h = grid.len() as u16;
                        let pkt_maze = pack_header_and(&hdr_maze, &ServerToClient::Maze {
                            w: maze_w,
                            h: maze_h,
                            data: grid_bits.clone(),
                        });
                        let _ = socket.send_to(&pkt_maze, from);

                        // Welcome with spawn
                        let hdr_out = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                        let pkt = pack_header_and(
                            &hdr_out,
                            &(ServerToClient::Welcome { player_id: pid, spawn_x: sx, spawn_y: sy, seed: level_seed })
                        );
                        let _ = socket.send_to(&pkt, from);

                        // Lobby snapshot
                        let info = LobbyInfo {
                            players: players.clone(),
                            levels: levels.clone(),
                            current_level: current_level.clone(),
                            max_players: cfg.max_players,
                            lobby_elapsed_ms: first_join_time.map(|t| t.elapsed().as_millis() as u32).unwrap_or(0),
                        };
                        let hdr_out2 = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                        let pkt2 = pack_header_and(&hdr_out2, &ServerToClient::Lobby(info));
                        let _ = socket.send_to(&pkt2, from);
                    }

                    ClientToServer::QueryLobby => {
                        let info = LobbyInfo {
                            players: players.clone(),
                            levels: levels.clone(),
                            current_level: current_level.clone(),
                            max_players: cfg.max_players,
                            lobby_elapsed_ms: first_join_time.map(|t| t.elapsed().as_millis() as u32).unwrap_or(0),
                        };
                        let hdr_out = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                        let pkt = pack_header_and(&hdr_out, &ServerToClient::Lobby(info));
                        let _ = socket.send_to(&pkt, from);
                        println!("[server] Sent Lobby to {}", from);
                    }

                    ClientToServer::Ping { nonce } => {
                        let hdr_out = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                        let pkt = pack_header_and(&hdr_out, &(ServerToClient::Pong { nonce }));
                        let _ = socket.send_to(&pkt, from);
                    }

                    ClientToServer::Join { .. } => {
                        // TODO: validation; you keep current_level fixed per spec
                    }

                    ClientToServer::Input {
                        input_seq,
                        dt_ms: _,
                        up,
                        down,
                        left,
                        right,
                        aim_x,
                        aim_y,
                        client_x,
                        client_y,
                        client_angle,
                    } => {
                        if let Some(ci) = by_addr.get_mut(&from) {
                            ci.last_input_seq = input_seq;
                            if let Some(st) = states.get_mut(&ci.id) {
                                // Update last-known inputs; movement is applied in fixed-tick sim below
                                st.up = up;
                                st.down = down;
                                st.left = left;
                                st.right = right;
                                st.aim_x = aim_x;
                                st.aim_y = aim_y;
                                st.angle = f32::atan2(aim_y, aim_x);
                                // Optional: compare client pose hint vs server state (silent)
                                let _ = (client_x, client_y, client_angle);
                            }
                        }
                    }

                    ClientToServer::Shoot { input_seq: _, dir_x, dir_y } => {
                        // Hitscan: find first player along aim dir before a wall
                        if let Some(ci) = by_addr.get(&from) {
                            if let Some(shooter) = states.get(&ci.id).cloned() {
                                // Match enemy.png size exactly: 383x652 (width x height in pixels)
                                // Billboard world height = 1.0 tile; width = aspect * height.
                                const ENEMY_TEX_W: f32 = 383.0;
                                const ENEMY_TEX_H: f32 = 652.0;
                                const ENEMY_WORLD_H: f32 = 1.0; // keep in sync with client sprite scale
                                let enemy_half_width = ((ENEMY_TEX_W / ENEMY_TEX_H) * ENEMY_WORLD_H) * 0.5;
                                let mut t = 0.0f32;
                                let max_t = 20.0f32; // tiles
                                let step = 0.05f32;
                                let norm = (dir_x * dir_x + dir_y * dir_y).sqrt().max(1e-5);
                                let ux = dir_x / norm;
                                let uy = dir_y / norm;
                                let right_x = -uy; // camera right vector based on shooter aim
                                let right_y = ux;
                                let mut hit_player: Option<u32> = None;

                                while t < max_t {
                                    t += step;
                                    let px = shooter.x + ux * t;
                                    let py = shooter.y + uy * t;
                                    let gx = px.floor() as isize;
                                    let gy = py.floor() as isize;
                                    if gy < 0 || gx < 0 || gy as usize >= grid.len() || gx as usize >= grid[0].len() {
                                        break;
                                    }
                                    if grid[gy as usize][gx as usize] != 0 {
                                        break; // hit wall first
                                    }
                                    for (pid, st) in states.iter() {
                                        if *pid == shooter.id { continue; }
                                        let dx = st.x - px;
                                        let dy = st.y - py;
                                        // Test lateral distance (perpendicular to aim) within billboard half-width
                                        let lateral = dx * right_x + dy * right_y;
                                        if lateral.abs() <= enemy_half_width {
                                            hit_player = Some(*pid);
                                            break;
                                        }
                                    }
                                    if hit_player.is_some() { break; }
                                }

                                if let Some(victim_id) = hit_player {
                                    if let Some(v) = states.get_mut(&victim_id) {
                                        if v.hp > 0 { v.hp -= 1; }
                                    }
                                    // Notify all about hit
                                    for (addr, _) in by_addr.iter() {
                                        let peer2 = net_state.entry(*addr).or_default();
                                        let hdr_out = make_header_for_send(peer2, server_start.elapsed().as_millis() as u32);
                                        let pkt = pack_header_and(&hdr_out, &ServerToClient::Hit { victim_id, by_id: shooter.id });
                                        let _ = socket.send_to(&pkt, addr);
                                    }
                                    // Remove if dead and check for winner
                                    if let Some(v) = states.get(&victim_id) { if v.hp == 0 { states.remove(&victim_id); } }
                                    players.retain(|p| states.contains_key(&p.id));

                                    if states.len() == 1 {
                                        let winner_id = states.values().next().unwrap().id;
                                        for (addr, _) in by_addr.iter() {
                                            let peer2 = net_state.entry(*addr).or_default();
                                            let hdr_out = make_header_for_send(peer2, server_start.elapsed().as_millis() as u32);
                                            let pkt = pack_header_and(&hdr_out, &ServerToClient::Winner { player_id: winner_id });
                                            let _ = socket.send_to(&pkt, addr);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock
            //         || e.kind() == std::io::ErrorKind::ConnectionReset => {
            //     // Windows UDP: يصير ConnectionReset لما الكلاينت يسكر. تجاهله.
            // }
            // Err(ref e) if e.raw_os_error() == Some(10054) => {
            // Err(e) => { eprintln!("[server] recv error: {}", e); }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                // لا يوجد بيانات الآن (سوكت non-blocking)
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::ConnectionReset => {
                // Windows UDP: يحصل WSAECONNRESET (10054) لما الكلاينت يقفل. تجاهله.
            }
            Err(e) => {
                eprintln!("[server] recv error: {}", e);
            }
        }
        // Fixed-tick simulation step(s)
        {
            let elapsed = last_sim.elapsed().as_secs_f32();
            last_sim = Instant::now();
            sim_accum += if elapsed.is_finite() { elapsed.min(0.25) } else { 0.0 };

            while sim_accum >= sim_dt {
                sim_accum -= sim_dt;
                // Integrate all players using their last known inputs
                for (_pid, st) in states.iter_mut() {
                    let (vx, vy) = build_motion_vec(MoveInput {
                        up: st.up,
                        down: st.down,
                        left: st.left,
                        right: st.right,
                        aim_x: st.aim_x,
                        aim_y: st.aim_y,
                    });
                    let dx = vx * MOVE_SPEED * sim_dt;
                    let dy = vy * MOVE_SPEED * sim_dt;
                    let (nx, ny) = slide_move(&grid, st.x, st.y, dx, dy, PLAYER_RADIUS);
                    st.x = nx; st.y = ny;
                }
            }
        }

        // broadcast world snapshot ~20Hz (decoupled from input receipt)
        if last_broadcast.elapsed() >= Duration::from_millis(50) {
            last_broadcast = Instant::now();
            tick_counter = tick_counter.wrapping_add(1);

            // Build shared players vec once
            let players_vec: Vec<PlayerState> = states
                .values()
                .map(|p| PlayerState {
                    id: p.id,
                    x: p.x,
                    y: p.y,
                    angle: p.angle,
                    hp: p.hp,
                    vx: 0.0,
                    vy: 0.0,
                    ..Default::default()
                })
                .collect();

            for (addr, ci) in by_addr.iter() {
                let peer = net_state.entry(*addr).or_default();
                let hdr_out = make_header_for_send(peer, server_start.elapsed().as_millis() as u32);
                let mut snap = Snapshot { 
                    players: players_vec.clone(),
                    level_id: current_level.clone(),
                    ..Default::default()
                };
                snap.tick = tick_counter;
                snap.you_id = ci.id;
                snap.last_applied_input_seq = ci.last_input_seq;
                let pkt = pack_header_and(&hdr_out, &ServerToClient::Snapshot(snap));
                let _ = socket.send_to(&pkt, addr);
            }
        }

        std::thread::sleep(Duration::from_millis(1));
    }
}

fn prompt_server_setup() -> (u32, i32, i32) {
    let mut max_players: u32 = 4;
    let mut difficulty: u32 = 3; // 2=easy,3=medium,4=hard
    let map_step = |d: u32| -> i32 { match d { 2=>4, 3=>3, 4=>2, _=>3 } };

    if let Ok(sdl) = sdl2::init() {
        if let Ok(video) = sdl.video() {
            if let Ok(ttf) = sdl2::ttf::init() {
                let font = ttf.load_font("assets/Arial.ttf", 24).ok();
                if let Ok(window) = video.window("Server Setup", 800, 800).position_centered().build() {
                    if let Ok(mut canvas) = window.into_canvas().accelerated().build() {
                        if let Ok(mut events) = sdl.event_pump() {
                            'ui: loop {
                                for e in events.poll_iter() {
                                    use sdl2::event::Event; use sdl2::keyboard::Keycode;
                                    match e {
                                        Event::Quit{..} => break 'ui,
                                        Event::KeyDown{ keycode: Some(Keycode::Return), .. } => break 'ui,
                                        Event::KeyDown{ keycode: Some(Keycode::Escape), .. } => break 'ui,
                                        Event::KeyDown{ keycode: Some(Keycode::Num2), .. } => { difficulty = 2; }
                                        Event::KeyDown{ keycode: Some(Keycode::Num3), .. } => { difficulty = 3; }
                                        Event::KeyDown{ keycode: Some(Keycode::Num4), .. } => { difficulty = 4; }
                                        Event::KeyDown{ keycode: Some(Keycode::Up), .. } => { max_players = (max_players+1).min(16); }
                                        Event::KeyDown{ keycode: Some(Keycode::Down), .. } => { max_players = (max_players.saturating_sub(1)).max(2); }
                                        _ => {}
                                    }
                                }
                                use sdl2::pixels::Color; use sdl2::rect::Rect;
                                canvas.set_draw_color(Color::RGB(16,20,28));
                                let _ = canvas.clear();

                                let draw = |c: &mut sdl2::render::Canvas<sdl2::video::Window>, f: &Option<sdl2::ttf::Font>, txt: &str, x: i32, y: i32| {
                                    if let Some(ff) = f {
                                        if let Ok(s) = ff.render(txt).blended(Color::RGB(230,230,230)) {
                                            if let Ok(t) = c.texture_creator().create_texture_from_surface(&s) {
                                                let _ = c.copy(&t, None, Some(Rect::new(x,y,s.width(),s.height())));
                                            }
                                        }
                                    }
                                };
                                draw(&mut canvas, &font, "Server Setup", 20, 20);
                                draw(&mut canvas, &font, &format!("Max Players: {} (Up/Down)", max_players), 20, 70);
                                draw(&mut canvas, &font, "Difficulty: 2=Easy, 3=Medium, 4=Hard (press number)", 20, 110);
                                draw(&mut canvas, &font, &format!("Current: {}", difficulty), 20, 140);
                                draw(&mut canvas, &font, "Press Enter to start", 20, 175);
                                let _ = canvas.present();
                                std::thread::sleep(Duration::from_millis(10));
                            }
                        }
                    }
                }
            }
        }
    }
    let mut grid_size = {match max_players {
        1..=4 => 15,
        5..=8 => 30,
        9..=16 => 45,
        _ => 30,
    }};
    if difficulty == 4 {
        grid_size = 45;
    }
    (max_players, map_step(difficulty), grid_size)
}

fn update_recv_ack(peer: &mut PeerNet, incoming_seq: u32) {
    if incoming_seq > peer.last_recv_seq {
        let shift = incoming_seq.saturating_sub(peer.last_recv_seq);
        if shift >= 32 {
            peer.recv_mask = 0;
        } else if shift > 0 {
            peer.recv_mask = (peer.recv_mask << shift) | 1;
        }
        peer.last_recv_seq = incoming_seq;
    } else {
        let diff = peer.last_recv_seq.saturating_sub(incoming_seq);
        if diff > 0 && diff <= 32 {
            peer.recv_mask |= 1 << (diff - 1);
        }
    }
}

fn make_header_for_send(peer: &mut PeerNet, time_ms: u32) -> Header {
    let h = Header {
        seq: peer.next_seq,
        ack: peer.last_recv_seq,
        ack_bits: peer.recv_mask,
    time_ms,
    };
    peer.next_seq = peer.next_seq.wrapping_add(1);
    h
}
