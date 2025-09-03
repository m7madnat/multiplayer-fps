// path: client/src/main.rs
// Networked UDP client + SDL2 rendering + Start Screen (IP:Port + Name) + HUD name + FPS.

mod messages;
mod interp;
mod network;

mod graphics;
mod ui;
mod ui_start; // شاشة البداية
mod levels; // kept only for grid dims; generation will be server-side
mod player;
mod bullets;

use messages::*;
use interp::{ Interpolator, InputCmd };
use network::{ Net, ClientRel };

use std::net::{ ToSocketAddrs, SocketAddr };
use std::time::{ Duration, Instant };
use std::thread;

use sdl2::event::Event;
use sdl2::keyboard::{ Keycode, Scancode };
use sdl2::image::{ self, InitFlag, LoadTexture };
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use graphics::{ ray_cast, draw_weapon, draw_remote_players, draw_crosshair };
use bullets::{ Bullet, update_bullets, draw_bullets };
use levels::{ GRID_W, GRID_H, unpack_bits };
use ui::{ draw_minimap_from_states };
use player::Player;
// Client no longer integrates local movement; positions come from server snapshots

// === Window/Camera constants ===
pub const SCREEN_W: i32 = 1200;
pub const SCREEN_H: i32 = 800;
pub const FOV: f32 = std::f32::consts::FRAC_PI_3;
pub const MOUSE_SENS: f32 = 0.0025;

fn now_ms(t0: Instant) -> u32 {
    t0.elapsed().as_millis() as u32
}

// --- HUD: draw player name (with small shadow) ---
fn draw_name_hud(
    canvas: &mut Canvas<Window>,
    font: &sdl2::ttf::Font,
    name: &str
) -> Result<(), String> {
    let label = format!("Player: {}", if name.trim().is_empty() { "Player" } else { name });
    let tex_creator = canvas.texture_creator();

    // shadow (moved up)
    let sh = font
        .render(&label)
        .blended(Color::RGB(0, 0, 0))
        .map_err(|e| e.to_string())?;
    let sh_tex = tex_creator.create_texture_from_surface(&sh).map_err(|e| e.to_string())?;
    canvas.copy(&sh_tex, None, Some(Rect::new(25, 200, sh.width(), sh.height())))?;

    // text (moved up)
    let fg = font
        .render(&label)
        .blended(Color::RGB(255, 255, 255))
        .map_err(|e| e.to_string())?;
    let fg_tex = tex_creator.create_texture_from_surface(&fg).map_err(|e| e.to_string())?;
    canvas.copy(&fg_tex, None, Some(Rect::new(22, 195, fg.width(), fg.height())))?;

    Ok(())
}

// --- HUD: draw FPS (top-right) ---
fn draw_fps(canvas: &mut Canvas<Window>, font: &sdl2::ttf::Font, fps: u32) -> Result<(), String> {
    let txt = format!("FPS: {}", fps);
    let tex_creator = canvas.texture_creator();

    let sh = font
        .render(&txt)
        .blended(Color::RGB(0, 0, 0))
        .map_err(|e| e.to_string())?;
    let sh_tex = tex_creator.create_texture_from_surface(&sh).map_err(|e| e.to_string())?;
    canvas.copy(&sh_tex, None, Some(Rect::new(SCREEN_W - 150 + 1, 21, sh.width(), sh.height())))?;

    let fg = font
        .render(&txt)
        .blended(Color::RGB(255, 255, 255))
        .map_err(|e| e.to_string())?;
    let fg_tex = tex_creator.create_texture_from_surface(&fg).map_err(|e| e.to_string())?;
    canvas.copy(&fg_tex, None, Some(Rect::new(SCREEN_W - 150, 20, fg.width(), fg.height())))?;
    Ok(())
}

fn main() -> Result<(), String> {
    // ---------- SDL + TTF + Window ----------
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let ttf = sdl2::ttf::init().map_err(|e| e.to_string())?;
    let _font_ui = ttf.load_font("assets/Arial.ttf", 22).map_err(|e| e.to_string())?;
    let _font_title = ttf.load_font("assets/Arial.ttf", 64).map_err(|e| e.to_string())?;

    let _font = ttf.load_font("assets/Arial.ttf", 18).map_err(|e| e.to_string())?;

    let window = video
        .window("Multiplayer FPS (Networked)", SCREEN_W as u32, SCREEN_H as u32)
        .position_centered()
        .resizable()
        .build()
        .map_err(|e| e.to_string())?;

    let mut canvas = window
        .into_canvas()
        .accelerated()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;

    let mut event_pump = sdl.event_pump()?;

    // fonts
    #[cfg(target_os = "windows")]
    let font_path = "C:\\Windows\\Fonts\\arial.ttf";
    #[cfg(target_os = "macos")]
    let font_path = "/System/Library/Fonts/Supplemental/Arial.ttf";
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let font_path = "assets/Arial.ttf";
    let font = ttf.load_font(font_path, 28)?;

    // ---------- SDL_image init (before load_texture) ----------
    let _img = image::init(InitFlag::PNG | InitFlag::JPG).map_err(|e| e.to_string())?;

    // ---------- Start Screen (collect IP + Name) ----------
    video.text_input().start(); // enable TextInput events
    sdl.mouse().set_relative_mouse_mode(false); // free mouse while typing

    let (server_addr_str, player_name) = ui_start::start_screen_loop(
        &mut canvas,
        &font,
        &mut event_pump
    )?;

    video.text_input().stop();
    sdl.mouse().set_relative_mouse_mode(true);

    // ---------- Resolve server ----------
    let server_addr: SocketAddr = server_addr_str
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| "invalid server addr".to_string())?;

    // ---------- Bind client UDP ----------
    let net = Net::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    println!(
        "[client] bound on {}",
        net
            .socket()
            .local_addr()
            .map_err(|e| e.to_string())?
    );

    // Timers & reliability
    let start = Instant::now();
    let mut rel = ClientRel::default();
    // Smoothed offset to map server time_ms to local timeline
    let mut srv_time_offset_ms: Option<f64> = None;

    // Interpolator
    let mut interp = Interpolator::new();

    let mut last_players: Vec<PlayerState> = Vec::new();
    let mut my_id: u32 = 0;

    // ---------- Z-buffer ----------
    let mut zbuf = vec![f32::INFINITY; SCREEN_W as usize];

    // ---------- Level / grid ----------
    // let mut grid = vec![vec![1u8; GRID_W]; GRID_H];
    // carve1(1, 1, &mut grid);
    // clean_sides(&mut grid);

    let mut grid = vec![vec![1u8; GRID_W]; GRID_H];

    let mut server_seed: Option<u64> = None;
    let mut grid_built = false;

    // ---------- Player spawn ----------
    let mut spawn_pos: Option<(f32, f32)> = None;
    let mut player = Player {
        x: 1.5,
        y: 1.5,
        angle: 0.0,
        fov: FOV,
        pitch: 0.0,
    };

    // ---------- Assets / weapon ----------
    let texture_creator = canvas.texture_creator();
    let weapon_tex = texture_creator.load_texture("assets/player.png")?; // weapon in-hand
    let enemy_tex = match texture_creator.load_texture("assets/enemy.png") {
        Ok(tex) => tex,
        Err(_) => {
            // Fallback: generate a simple placeholder sprite texture (64x96)
            let mut tex = texture_creator
                .create_texture_target(PixelFormatEnum::RGBA8888, 64, 96)
                .map_err(|e| e.to_string())?;
            canvas
                .with_texture_canvas(&mut tex, |tc| {
                    // clear transparent
                    tc.set_draw_color(Color::RGBA(0, 0, 0, 0));
                    let _ = tc.clear();
                    // body
                    tc.set_draw_color(Color::RGB(200, 60, 60));
                    let _ = tc.fill_rect(Rect::new(8, 16, 48, 72));
                    // head
                    tc.set_draw_color(Color::RGB(240, 210, 210));
                    let _ = tc.fill_rect(Rect::new(20, 0, 24, 24));
                    // simple eyes
                    tc.set_draw_color(Color::RGB(30, 30, 30));
                    let _ = tc.fill_rect(Rect::new(26, 8, 3, 3));
                    let _ = tc.fill_rect(Rect::new(35, 8, 3, 3));
                })
                .map_err(|e| e.to_string())?;
            tex
        }
    };

    // ---------- Bullets ----------
    let mut bullets: Vec<Bullet> = Vec::new();
    let mut last_frame = Instant::now();

    // ---------- FPS counters ----------
    let mut frames: u32 = 0;
    let mut fps: u32 = 0;
    let mut last_fps_tick = Instant::now();
    let mut winner: Option<u32> = None;

    // ---------- Send Hello once ----------
    {
        let hdr = rel.make_header(now_ms(start));
        net
            .send_msg(server_addr, &hdr, &(ClientToServer::Hello { name: player_name.to_string() }))
            .map_err(|e| e.to_string())?;
        println!("[client] Sent Hello as '{}'", player_name);
    }

    // Schedule rates
    let send_interval_ms = (1000 / (NET_SEND_RATE_HZ as u64)).max(1); // ~20Hz
    let mut last_ping = Instant::now();
    let mut last_input = Instant::now();
    let mut input_seq: u32 = 0;

    let mut got_welcome = false;
    let mut sent_query_lobby = false;
    let mut in_lobby = true;
    let mut last_lobby_info: Option<LobbyInfo> = None;

    let _last_snap_log = Instant::now();
    let mut last_pong_log = Instant::now();

    let mut buf = [0u8; MAX_PACKET];

    'game: loop {
        // ===== SDL events =====
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                    break 'game;
                }
                Event::MouseMotion { xrel, yrel, .. } => {
                    player.angle += (xrel as f32) * MOUSE_SENS;
                    player.pitch = (player.pitch - (yrel as f32) * MOUSE_SENS).clamp(-0.8, 0.8);
                }
                Event::MouseButtonDown { mouse_btn, .. } => {
                    if mouse_btn == sdl2::mouse::MouseButton::Left {
                        let dir_x = player.angle.cos();
                        let dir_y = player.angle.sin();
                        bullets.push(Bullet {
                            x: player.x + dir_x * 0.5,
                            y: player.y + dir_y * 0.5,
                            dir_x,
                            dir_y,
                            speed: 20.0,
                        });
                        // Send Shoot to server (hitscan handled server-side)
                        input_seq = input_seq.wrapping_add(1);
                        let hdr = rel.make_header(now_ms(start));
                        let _ = net.send_msg(
                            server_addr,
                            &hdr,
                            &ClientToServer::Shoot { input_seq, dir_x, dir_y }
                        );
                    }
                }
                _ => {}
            }
        }

        // ===== Timing (dt) =====
        let now = Instant::now();
        let dt = (now - last_frame).as_secs_f32();
        last_frame = now;

    // ===== Keyboard state (for input sending only; no local integration) =====
    let kbd = event_pump.keyboard_state();

        // ===== Network receive =====
        if let Ok((n, _from)) = net.recv_raw(&mut buf) {
            if let Some((hdr, msg)) = net.try_unpack::<ServerToClient>(&buf[..n]) {
                // Reliability acks
                rel.on_recv(hdr.seq);

                match msg {
                    ServerToClient::Welcome { player_id, spawn_x, spawn_y, seed } => {
                        println!(
                            "[client] WELCOME: player_id={player_id}, spawn=({spawn_x:.2},{spawn_y:.2}), seed={seed}, srv_time={}",
                            hdr.time_ms
                        );
                        got_welcome = true;
                        my_id = player_id;
                        server_seed = Some(seed);
                        spawn_pos = Some((spawn_x, spawn_y));
                    }

                    ServerToClient::Maze { w, h, data } => {
                        // Build grid from packed bits
                        let w = w as usize; let h = h as usize;
                        grid = unpack_bits(w, h, &data);
                        grid_built = true;
                        println!("[client] Maze received: {}x{} ({} bytes)", w, h, data.len());
                    }

                    ServerToClient::Snapshot(snap) => {
                        // Map server header time to local time using a smoothed offset
                        let local_now = now_ms(start) as f64;
                        let sample = local_now - (hdr.time_ms as f64);
                        srv_time_offset_ms = Some(match srv_time_offset_ms {
                            Some(off) => off * 0.9 + sample * 0.1,
                            None => sample,
                        });
                        let adjusted_time = ((hdr.time_ms as f64) + srv_time_offset_ms.unwrap())
                            .clamp(0.0, u32::MAX as f64) as u32;
                        interp.push_snapshot(adjusted_time, snap);
                    }

                    ServerToClient::Pong { .. } => {
                        if last_pong_log.elapsed() >= Duration::from_secs(5) {
                            println!("[client] PONG");
                            last_pong_log = Instant::now();
                        }
                    }

                    ServerToClient::Hit { victim_id, by_id } => {
                        println!("[client] HIT: victim={victim_id} by={by_id}");
                    }

                    ServerToClient::Winner { player_id } => {
                        winner = Some(player_id);
                        if player_id == my_id { println!("[client] YOU WIN!"); } else { println!("[client] Winner: {player_id}"); }
                    }

                    ServerToClient::Lobby(info) => {
                        // store for lobby logic and lightweight HUD
                        let count = info.players.len();
                        let maxp = info.max_players;
                        let level = info.current_level.clone();
                        println!("[client] LOBBY: players={count}/{maxp}, current_level={level}");
                        last_lobby_info = Some(info);
                    }
                }
            }
        }

        // Always sample interpolation each frame (independent of packet arrival)
        if let Some(s) = interp.sample(now_ms(start)) {
            let s = interp.reconcile_you(s);
            last_players = s.players.clone();
            // Drive our local camera/player position from the authoritative snapshot
            if my_id != 0 {
                if let Some(me) = last_players.iter().find(|p| p.id == my_id) {
                    // Update only position to avoid input feel lag on angle
                    player.x = me.x;
                    player.y = me.y;
                }
            }
            if server_seed.is_none() && s.level_hash != 0 { server_seed = Some(s.level_hash); }
        }

        // ===== After Welcome: QueryLobby once =====
        if got_welcome && !sent_query_lobby {
            let hdr = rel.make_header(now_ms(start));
            let _ = net.send_msg(server_addr, &hdr, &ClientToServer::QueryLobby);
            sent_query_lobby = true;
            println!("[client] Sent QueryLobby");
        }
        // While in lobby, keep pinging QueryLobby every 1s to refresh
        if in_lobby && last_ping.elapsed() >= Duration::from_secs(1) {
            last_ping = Instant::now();
            let hdr = rel.make_header(now_ms(start));
            let _ = net.send_msg(server_addr, &hdr, &ClientToServer::QueryLobby);
        }
        // Apply spawn once both Welcome and Maze are in
        if grid_built {
            if let Some((sx, sy)) = spawn_pos.take() {
                player.x = sx; player.y = sy;
                println!("[client] Spawned at ({sx:.2}, {sy:.2})");
            }
        }
        // ===== Ping every 1s =====
        if last_ping.elapsed() >= Duration::from_secs(1) {
            last_ping = Instant::now();
            let hdr = rel.make_header(now_ms(start));
            let ping = ClientToServer::Ping { nonce: now_ms(start) };
            let _ = net.send_msg(server_addr, &hdr, &ping);
        }

        // ===== Send Input @ NET_SEND_RATE_HZ =====
        if last_input.elapsed() >= Duration::from_millis(send_interval_ms) {
            last_input = Instant::now();
            input_seq = input_seq.wrapping_add(1);

            let up = kbd.is_scancode_pressed(Scancode::W) || kbd.is_scancode_pressed(Scancode::Up);
            let down = kbd.is_scancode_pressed(Scancode::S) || kbd.is_scancode_pressed(Scancode::Down);
            let left = kbd.is_scancode_pressed(Scancode::A) || kbd.is_scancode_pressed(Scancode::Left);
            let right = kbd.is_scancode_pressed(Scancode::D) || kbd.is_scancode_pressed(Scancode::Right);

            let cmd = InputCmd {
                seq: input_seq,
                dt_ms: send_interval_ms as u16,
                up,
                down,
                left,
                right,
                aim_x: player.angle.cos(),
                aim_y: player.angle.sin(),
            };
            interp.register_sent_input(cmd.clone());

            let hdr = rel.make_header(now_ms(start));
            let input_msg = ClientToServer::Input {
                input_seq: cmd.seq,
                dt_ms: cmd.dt_ms,
                up: cmd.up,
                down: cmd.down,
                left: cmd.left,
                right: cmd.right,
                aim_x: cmd.aim_x,
                aim_y: cmd.aim_y,
                client_x: player.x,
                client_y: player.y,
                client_angle: player.angle,
            };
            let _ = net.send_msg(server_addr, &hdr, &input_msg);
        }

        // ===== FPS counters update =====
        frames += 1;
        if last_fps_tick.elapsed().as_secs_f32() >= 1.0 {
            fps = frames;
            frames = 0;
            last_fps_tick = Instant::now();
        }

        // Lobby start condition: full or >=60s elapsed and there is at least one other player
        if in_lobby {
            if let Some(ref info) = last_lobby_info {
                let num_players = info.players.len();
                let full = (num_players as u32) >= info.max_players;
                let lobby_elapsed = info.lobby_elapsed_ms;
                let timeout = lobby_elapsed >= 10_000; // 60s since first player joined (server clock)
                let other_exists = num_players >= 2; // you + at least one other
                if full || (timeout && other_exists) {
                    in_lobby = false;
                    println!("[client] Leaving lobby: full={} timeout={} players={}.", full, timeout, num_players);
                }
            }
        }

        // ===== Render =====
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();

        if !in_lobby {
            // 3D columns + z-buffer fill
            ray_cast(&mut canvas, &grid, &player, SCREEN_W, SCREEN_H, &mut zbuf)?;
        } else {
            // Simple lobby screen overlay
            use sdl2::pixels::Color;
            use sdl2::rect::Rect;
            canvas.set_draw_color(Color::RGB(10, 10, 20));
            let _ = canvas.fill_rect(Rect::new(0, 0, SCREEN_W as u32, SCREEN_H as u32));

            if let Some(ref info) = last_lobby_info {
                let elapsed = info.lobby_elapsed_ms;
                let remain = 60_000i32.saturating_sub(elapsed as i32) / 1000;
                let txt = format!(
                    "Lobby: {}/{} players. Auto-start in {}s if >=2 players (server clock).",
                    info.players.len(), info.max_players, remain.max(0)
                );
                let tex_creator = canvas.texture_creator();
                let surf = font
                    .render(&txt)
                    .blended(Color::RGB(240, 240, 240))
                    .map_err(|e| e.to_string())?;
                let tex = tex_creator.create_texture_from_surface(&surf).map_err(|e| e.to_string())?;
                let dst = Rect::new(30, SCREEN_H/2 - 20, surf.width(), surf.height());
                let _ = canvas.copy(&tex, None, Some(dst));
            }
        }

        // Remote billboards
        if !in_lobby {
            draw_remote_players(&mut canvas, &player, &last_players, my_id, SCREEN_W, SCREEN_H, &zbuf, &enemy_tex)?;
        }

        // Bullets
        if !in_lobby {
            update_bullets(&mut bullets, dt, &grid);
            draw_bullets(&mut canvas, &bullets, &player, &zbuf)?;
        }

    // Weapon and crosshair
    draw_weapon(&mut canvas, &weapon_tex, SCREEN_W, SCREEN_H)?;
    draw_crosshair(&mut canvas, SCREEN_W, SCREEN_H, 8, Color::RGB(255, 255, 255))?;

        // HUD
        canvas.set_viewport(None);
        canvas.set_clip_rect(None);
        if !in_lobby {
            // Use server snapshot-based minimap for identical cross-client view
            draw_minimap_from_states(&mut canvas, &grid, &last_players, my_id)?;
            draw_name_hud(&mut canvas, &font, &player_name)?; // اسم اللاعب
            draw_fps(&mut canvas, &font, fps)?; // FPS
            if let Some(wid) = winner {
                let msg = if wid == my_id { "YOU WIN" } else { "GAME OVER" };
                let tex_creator = canvas.texture_creator();
                let surf = font
                    .render(msg)
                    .blended(Color::RGB(255, 230, 0))
                    .map_err(|e| e.to_string())?;
                let tex = tex_creator.create_texture_from_surface(&surf).map_err(|e| e.to_string())?;
                let dst = Rect::new(SCREEN_W/2 - (surf.width() as i32)/2, 60, surf.width(), surf.height());
                let _ = canvas.copy(&tex, None, Some(dst));
            }
        }

        canvas.present();
        thread::sleep(Duration::from_millis(2));
    }

    #[allow(unreachable_code)]
    Ok(())
}
