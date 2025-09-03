use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use crate::{SCREEN_W, SCREEN_H};

#[derive(Copy, Clone, PartialEq, Eq)]
enum Focus {
    Ip,
    Name,
}

fn draw_text(
    canvas: &mut Canvas<Window>,
    font: &sdl2::ttf::Font,
    text: &str,
    x: i32,
    y: i32,
    color: Color,
) -> Result<(u32, u32), String> {
    let tex_creator = canvas.texture_creator();
    let surf = font.render(text).blended(color).map_err(|e| e.to_string())?;
    let tex = tex_creator
        .create_texture_from_surface(&surf)
        .map_err(|e| e.to_string())?;
    let w = surf.width();
    let h = surf.height();
    canvas.copy(&tex, None, Some(Rect::new(x, y, w, h)))?;
    Ok((w, h))
}

fn draw_text_scaled(
    canvas: &mut Canvas<Window>,
    font: &sdl2::ttf::Font,
    text: &str,
    x_center: i32,
    y: i32,
    color: Color,
    scale: f32,
) -> Result<(u32, u32), String> {
    let tex_creator = canvas.texture_creator();
    let surf = font.render(text).blended(color).map_err(|e| e.to_string())?;
    let tex = tex_creator
        .create_texture_from_surface(&surf)
        .map_err(|e| e.to_string())?;

    let w = surf.width();
    let h = surf.height();
    let dst_w = (w as f32 * scale) as u32;
    let dst_h = (h as f32 * scale) as u32;

    let x = x_center - (dst_w as i32 / 2);
    canvas.copy(&tex, None, Some(Rect::new(x, y, dst_w, dst_h)))?;
    Ok((dst_w, dst_h))
}

// خلفية سايبر بانك متدرجة (بنفسجي إلى أسود)
fn draw_bg(canvas: &mut Canvas<Window>) -> Result<(), String> {
    for i in 0..SCREEN_H {
        let ratio = i as f32 / SCREEN_H as f32;
        let r = (30.0 + 40.0 * ratio) as u8;
        let g = (0.0 + 10.0 * ratio) as u8;
        let b = (40.0 + 80.0 * ratio) as u8;
        canvas.set_draw_color(Color::RGB(r, g, b));
        canvas.draw_line((0, i), (SCREEN_W, i))?;
    }
    Ok(())
}

// صناديق إدخال - بنفسجي داكن + نيون سماوي
fn draw_input_box(
    canvas: &mut Canvas<Window>,
    label: &str,
    value: &str,
    y: i32,
    font: &sdl2::ttf::Font,
    focused: bool,
) -> Result<(), String> {
    let box_w = 520;
    let box_h = 56;
    let x = SCREEN_W / 2 - box_w / 2;

    // ظل
    canvas.set_draw_color(Color::RGBA(0, 0, 0, 120));
    canvas.fill_rect(Rect::new(x + 4, y + 4, box_w as u32, box_h as u32))?;

    // خلفية بنفسجية داكنة
    canvas.set_draw_color(Color::RGBA(40, 0, 60, 220));
    canvas.fill_rect(Rect::new(x, y, box_w as u32, box_h as u32))?;

    // إطار نيون
    let border = if focused { Color::RGB(0, 255, 255) } else { Color::RGB(180, 100, 220) };
    canvas.set_draw_color(border);
    canvas.draw_rect(Rect::new(x, y, box_w as u32, box_h as u32))?;

    // اللابل
    let _ = draw_text(canvas, font, label, x + 12, y + 14, Color::RGB(255, 241, 0))?;

    // القيمة أو placeholder
    let shown = if value.is_empty() {
        if label.contains("IP") { "   127.0.0.1:40000" } else { " Enter your name..." }
    } else {
        value
    };
    let color = if value.is_empty() { Color::RGB(200, 200, 220) } else { Color::RGB(255, 255, 255) };
    let text_x = x + 180;
    let _ = draw_text(canvas, font, shown, text_x, y + 14, color)?;
    Ok(())
}

pub fn start_screen_loop(
    canvas: &mut Canvas<Window>,
    font: &sdl2::ttf::Font,
    event_pump: &mut sdl2::EventPump,
) -> Result<(String, String), String> {
    let mut ip = String::from("   127.0.0.1:40000");
    let mut name = String::new();
    let mut focus = Focus::Name;

    'menu: loop {
        for event in event_pump.poll_iter() {
            use sdl2::event::Event;
            use sdl2::keyboard::Keycode;

            match event {
                Event::Quit { .. } => return Err("Quit".into()),
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => return Err("Quit".into()),
                Event::KeyDown { keycode: Some(Keycode::Tab), .. } => {
                    focus = if focus == Focus::Name { Focus::Ip } else { Focus::Name };
                }
                Event::KeyDown { keycode: Some(Keycode::Backspace), .. } => {
                    match focus {
                        Focus::Ip => { ip.pop(); }
                        Focus::Name => { name.pop(); }
                    }
                }
                Event::KeyDown { keycode: Some(Keycode::Return), .. } => {
                    if !name.trim().is_empty() && ip.contains(':') && ip.len() >= 9 {
                        break 'menu;
                    }
                }
                Event::TextInput { text, .. } => {
                    match focus {
                        Focus::Ip => ip.push_str(&text),
                        Focus::Name => name.push_str(&text),
                    }
                }
                _ => {}
            }
        }

        // رسم
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();
        draw_bg(canvas)?;

        // العنوان الكبير - أصفر نيون + ظل أسود
        let scale = 2.6;
        let _ = draw_text_scaled(canvas, font, "MAZE WARS FPS",
            SCREEN_W / 2, 76 + 4, Color::RGB(0, 0, 0), scale)?;
        let _ = draw_text_scaled(canvas, font, "MAZE WARS FPS",
            SCREEN_W / 2, 76, Color::RGB(255, 241, 0), scale)?;

        // الصناديق
        draw_input_box(canvas, "Player Name:    ", &name, SCREEN_H / 2 - 90, font, focus == Focus::Name)?;
        draw_input_box(canvas, "Server IP:Port: ", &ip, SCREEN_H / 2 - 20, font, focus == Focus::Ip)?;

        // تعليمات - سماوي نيون
        let _ = draw_text(
            canvas,
            font,
            "TAB: switch field   ENTER: start   ESC: quit",
            SCREEN_W / 2 - 260,
            SCREEN_H / 2 + 60,
            Color::RGB(0, 255, 255),
        )?;

        canvas.present();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }

    if name.trim().is_empty() { name = "Player".into(); }
    Ok((ip.trim().to_string(), name.trim().to_string()))
}
