use font8x8::{UnicodeFonts, BASIC_FONTS, BLOCK_FONTS, BOX_FONTS, LATIN_FONTS};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use serde::Deserialize;
use std::path::Path;
use std::sync::mpsc::{channel, Sender, TryRecvError};
use std::time::Instant;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, FALSE, HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

// ===== SABİTLER =====
const CW: usize = 8;
const CH: usize = 10;

// ===== CANVAS =====
#[derive(Clone, Copy)]
struct Cell { ch: char, fg: (u8, u8, u8), bg: (u8, u8, u8) }
struct Canvas { w: usize, h: usize, cells: Vec<Cell> }

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self { w, h, cells: vec![Cell { ch: ' ', fg: (0,0,0), bg: (0,0,0) }; w*h] }
    }
    fn clear(&mut self, bg: (u8,u8,u8)) {
        for c in &mut self.cells { c.ch = ' '; c.fg = bg; c.bg = bg; }
    }
    #[inline]
    fn set(&mut self, x: usize, y: usize, ch: char, fg: (u8,u8,u8), bg: (u8,u8,u8)) {
        if x < self.w && y < self.h { self.cells[y*self.w+x] = Cell { ch, fg, bg }; }
    }
    #[inline]
    fn get_mut(&mut self, x: usize, y: usize) -> &mut Cell { &mut self.cells[y*self.w+x] }
}

// ===== BLIT =====
#[inline] fn rgb(c: (u8,u8,u8)) -> u32 { ((c.0 as u32)<<16)|((c.1 as u32)<<8)|c.2 as u32 }

fn blit(canvas: &Canvas, fb: &mut [u32], fb_w: usize, fb_h: usize) {
    for p in fb.iter_mut() { *p = 0; }
    for cy in 0..canvas.h {
        let y0 = cy*CH; if y0 >= fb_h { break; }
        for cx in 0..canvas.w {
            let x0 = cx*CW; if x0 >= fb_w { break; }
            let bg = rgb(canvas.cells[cy*canvas.w+cx].bg);
            let ymax = (y0+CH).min(fb_h); let xmax = (x0+CW).min(fb_w);
            for dy in y0..ymax { let row = dy*fb_w; for dx in x0..xmax { fb[row+dx] = bg; } }
        }
    }
    for cy in 0..canvas.h {
        let y0 = cy*CH+1; if y0 >= fb_h { break; }
        for cx in 0..canvas.w {
            let cell = &canvas.cells[cy*canvas.w+cx];
            if cell.ch == ' ' { continue; }
            let bmp = BASIC_FONTS.get(cell.ch)
                .or_else(|| LATIN_FONTS.get(cell.ch))
                .or_else(|| BOX_FONTS.get(cell.ch))
                .or_else(|| BLOCK_FONTS.get(cell.ch));
            let bmp = match bmp { Some(b) => b, None => continue };
            let fg = rgb(cell.fg); let x0 = cx*CW; if x0 >= fb_w { break; }
            for (gy, row) in bmp.iter().enumerate() {
                let py = y0+gy; if py >= fb_h { break; }
                for gx in 0..8 { if row & (1<<gx) != 0 { let px = x0+gx; if px < fb_w { fb[py*fb_w+px] = fg; } } }
            }
        }
    }
}

// ===== HSV =====
fn hsv(h: f32, s: f32, v: f32) -> (u8,u8,u8) {
    let h = h.rem_euclid(1.0)*6.0; let i = h.floor() as i32; let f = h - i as f32;
    let p = v*(1.0-s); let q = v*(1.0-s*f); let t = v*(1.0-s*(1.0-f));
    let (r,g,b) = match i.rem_euclid(6) {
        0=>(v,t,p), 1=>(q,v,p), 2=>(p,v,t), 3=>(p,q,v), 4=>(t,p,v), _=>(v,p,q),
    };
    ((r*255.0) as u8, (g*255.0) as u8, (b*255.0) as u8)
}

// ===== SCENE TRAIT =====
trait Scene: Send { fn name(&self) -> &str; fn update(&mut self, _t: f32, _dt: f32) {} fn draw(&self, _c: &mut Canvas, _t: f32) {} }

// ===== 1) LET IT HAPPEN =====
struct LetItHappen { lyrics: Vec<(f32, &'static str)> }
impl LetItHappen {
    fn new() -> Self { Self { lyrics: vec![
        (2.0,"It's always around me, all this noise"), (6.5,"But not nearly as loud as the voice saying"),
        (11.0,"\"Let it happen, let it happen\""), (15.5,"It's gonna feel so good"),
        (18.0,"Just let it happen, let it happen"), (23.0,"All this running around"),
        (27.0,"Trying to cover my eyes"), (31.0,"But I can't seem to shake the noise"),
        (35.5,"It's always around me, all this noise"), (40.0,"But not nearly as loud as the voice saying"),
        (44.5,"\"Let it happen, let it happen\""), (48.0,"It's gonna feel so good"),
        (50.5,"Just let it happen, let it happen"), (56.0,"Let it happen"), (59.0,"Let it happen..."),
    ]}}
}
impl Scene for LetItHappen {
    fn name(&self) -> &str { "Let It Happen - Tame Impala" }
    fn draw(&self, c: &mut Canvas, time: f32) {
        let w = c.w as f32; let h = c.h as f32;
        let chars: Vec<char> = " .:-=+*#%@".chars().collect();
        let beat = (time*2.0).fract(); let pulse = 1.0 - (beat*1.4).min(1.0)*0.25;
        for y in 0..c.h { let ny = y as f32/h; for x in 0..c.w { let nx = x as f32/w;
            let w1 = (nx*6.0+time*0.6).sin()*0.3+0.5; let w2 = (nx*4.0-time*0.4+ny*4.0).cos()*0.25+0.5;
            let w3 = (ny*5.0+time*0.25+nx*3.0).sin()*0.25+0.5; let w4 = (nx*8.0+ny*6.0+time*0.5).sin()*0.2+0.5;
            let v = (w1*0.30+w2*0.25+w3*0.25+w4*0.20).clamp(0.0,1.0);
            let (r,g,b) = if v < 0.4 { let f = v/0.4; ((80.0*f) as u8,(20.0*f) as u8,(120.0*f+20.0) as u8) }
                else if v < 0.7 { let f = (v-0.4)/0.3; ((80.0+100.0*f) as u8,(20.0+20.0*f) as u8,(140.0+40.0*f) as u8) }
                else { let f = (v-0.7)/0.3; ((180.0-100.0*f) as u8,(40.0+100.0*f) as u8,(180.0+75.0*f) as u8) };
            let (r,g,b) = (((r as f32)*pulse) as u8, ((g as f32)*pulse) as u8, ((b as f32)*pulse) as u8);
            let ch = chars[(v*8.5).min(8.0) as usize];
            let bg = if ny > 0.82 { (8,4,20) } else { (10,5,25) };
            c.set(x,y,ch,(r,g,b),bg);
        }}
        if let Some((t0, text)) = self.lyrics.iter().rev().find(|(t,_)| *t <= time) {
            let el = time - t0;
            let alpha = if el < 0.4 { el/0.4 } else if el > 3.6 { (1.0-(el-3.6)/0.4).max(0.0) } else { 1.0 };
            let br = (alpha*255.0) as u8; let txt: Vec<char> = text.chars().collect();
            let sx = c.w.saturating_sub(txt.len())/2; let y = (h*0.92) as usize;
            for (i,ch) in txt.iter().enumerate() { if sx+i < c.w { let cell = c.get_mut(sx+i,y); cell.ch = *ch; cell.fg = (br,br,br); cell.bg = (8,4,20); } }
        }
    }
}

// ===== 2) STARFIELD =====
struct Starfield { stars: Vec<(f32,f32,f32)> }
impl Starfield {
    fn new() -> Self { let mut seed = 0x9e3779b97f4a7c15u64; let mut stars = Vec::with_capacity(500);
        for _ in 0..500 { seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let x = ((seed%2000) as f32/1000.0)-1.0;
            seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let y = ((seed%2000) as f32/1000.0)-1.0;
            seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let z = (seed%100) as f32/100.0+0.05;
            stars.push((x,y,z)); } Self { stars } }
}
impl Scene for Starfield {
    fn name(&self) -> &str { "Starfield" }
    fn update(&mut self, _t: f32, dt: f32) { for s in &mut self.stars { s.2 -= dt*0.4; if s.2 < 0.03 { s.2 += 1.0; } } }
    fn draw(&self, c: &mut Canvas, _t: f32) { c.clear((0,0,0)); let cx = c.w as f32/2.0; let cy = c.h as f32/2.0;
        for (x,y,z) in &self.stars { let px = cx+x/z*cx*0.6; let py = cy+y/z*cy*0.6;
            if px<0.0||py<0.0||px>=c.w as f32||py>=c.h as f32 { continue; }
            let b = ((1.0-z)*255.0).clamp(0.0,255.0) as u8;
            let ch = if *z<0.2 {'@'} else if *z<0.4 {'*'} else if *z<0.7 {'+'} else {'.'};
            c.set(px as usize, py as usize, ch, (b,b,b), (0,0,0)); } }
}

// ===== 3) MATRIX =====
struct Matrix { cols: Vec<(f32,f32,Vec<char>)> }
impl Matrix {
    fn new() -> Self { let mut seed = 12345u64; let mut cols = Vec::with_capacity(250);
        for _ in 0..250 { seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let speed = 8.0+(seed%100) as f32*0.2;
            let y = -((seed%200) as f32); let mut chars = Vec::with_capacity(30);
            for _ in 0..30 { seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17;
                let ch = match (seed%4) as u8 { 0 => (b'0'+(seed%10) as u8) as char, 1 => (b'A'+(seed%26) as u8) as char,
                    2 => b"!@#$%&*+-=<>"[(seed%12) as usize] as char, _ => (b'a'+(seed%26) as u8) as char };
                chars.push(ch); } cols.push((y,speed,chars)); } Self { cols } }
}
impl Scene for Matrix {
    fn name(&self) -> &str { "Matrix" }
    fn update(&mut self, _t: f32, dt: f32) { for c in &mut self.cols { c.0 += c.1*dt; if c.0 > 80.0 { c.0 = -30.0; } } }
    fn draw(&self, cv: &mut Canvas, _t: f32) { cv.clear((0,0,0));
        for (i,col) in self.cols.iter().enumerate() { let x = (i*cv.w)/self.cols.len();
            for (j,ch) in col.2.iter().enumerate() { let y = (col.0+j as f32) as i32;
                if y<0||y>=cv.h as i32 { continue; }
                let fg = if j==0 { (200,255,200) } else { let f = (1.0-(j as f32/col.2.len() as f32)).max(0.0); (0,(f*240.0) as u8,(f*110.0) as u8) };
                cv.set(x,y as usize,*ch,fg,(0,0,0)); } } }
}

// ===== 4) PLASMA =====
struct Plasma;
impl Scene for Plasma {
    fn name(&self) -> &str { "Plasma" }
    fn draw(&self, c: &mut Canvas, t: f32) { let chars: Vec<char> = " .,:;*#%@".chars().collect();
        for y in 0..c.h { for x in 0..c.w { let px = x as f32*0.09; let py = y as f32*0.13;
            let v = (px+t).sin()+(py+t*0.7).sin()+((px+py)*0.5+t*1.3).sin()+((px-py)*0.7+t*0.9).sin();
            let v = ((v+4.0)/8.0).clamp(0.0,1.0); let ch = chars[(v*8.5).min(8.0) as usize];
            c.set(x,y,ch,hsv(v,0.85,0.35+v*0.65),(0,0,0)); } } }
}

// ===== 5) OCEAN =====
struct Ocean;
impl Scene for Ocean {
    fn name(&self) -> &str { "Ocean" }
    fn draw(&self, c: &mut Canvas, t: f32) { for x in 0..c.w {
        let w = (x as f32*0.09+t*1.4).sin()*3.0+(x as f32*0.04+t*0.6).sin()*2.0+(x as f32*0.15+t*2.0).sin()*1.0;
        let surf = (c.h as f32*0.35+w) as i32;
        for y in 0..c.h { let yy = y as i32;
            if yy < surf-1 { let d = yy as f32/surf.max(1) as f32; c.set(x,y,' ',(0,0,0),((25.0+d*60.0) as u8,(15.0+d*40.0) as u8,(50.0+d*80.0) as u8)); }
            else if yy == surf-1 || yy == surf { c.set(x,y,'~',(180,220,255),(20,40,80)); }
            else { let d = (yy-surf) as f32/(c.h as f32-surf as f32+1.0); let sh = (x as f32*0.2+yy as f32*0.3+t*2.0).sin()*0.3+0.5;
                c.set(x,y,'.',((10.0+d*20.0*sh) as u8,(40.0+d*80.0*sh) as u8,(90.0+d*120.0*sh) as u8),(5,10,25)); } } } }
}

// ===== 6) FIRE =====
struct Fire { heat: Vec<f32>, seed: u64, w: usize, h: usize }
impl Fire { fn new() -> Self { Self { heat: vec![0.0; 200*70], seed: 42, w: 200, h: 70 } } }
impl Scene for Fire {
    fn name(&self) -> &str { "Fire" }
    fn update(&mut self, _t: f32, dt: f32) { let w = self.w; let h = self.h; let steps = (dt*60.0).max(1.0) as u32;
        for _ in 0..steps { for x in 0..w { self.seed ^= self.seed<<13; self.seed ^= self.seed>>7; self.seed ^= self.seed<<17;
            self.heat[(h-1)*w+x] = (self.seed%100) as f32/100.0; }
            for y in (1..h).rev() { for x in 0..w { let xl = x.saturating_sub(1); let xr = if x+1 < w { x+1 } else { w-1 };
                let src = self.heat[y*w+x]; let avg = (self.heat[y*w+xl]+self.heat[y*w+x]+self.heat[y*w+xr])/3.0;
                self.heat[(y-1)*w+x] = ((src*0.3+avg*0.7)-0.015).max(0.0); } } } }
    fn draw(&self, c: &mut Canvas, _t: f32) { c.clear((0,0,0)); let chars: Vec<char> = " .:-=+*#%@".chars().collect();
        for y in 0..c.h { for x in 0..c.w { let sx = x*self.w/c.w; let sy = y*self.h/c.h; let v = self.heat[sy*self.w+sx];
            let ch = chars[(v*8.5).min(8.0) as usize]; let col = ((v*255.0).min(255.0) as u8,(v*140.0) as u8,(v*20.0) as u8);
            c.set(x,y,ch,col,(5,0,0)); } } }
}

// ===== 7) RAIN =====
struct Rain { drops: Vec<(f32,f32,f32)> }
impl Rain { fn new() -> Self { let mut seed = 7777u64; let mut drops = Vec::with_capacity(200);
    for _ in 0..200 { seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let x = (seed%1000) as f32/1000.0;
        seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let y = (seed%1000) as f32/1000.0-1.0;
        seed ^= seed<<13; seed ^= seed>>7; seed ^= seed<<17; let speed = 0.3+(seed%100) as f32/100.0;
        drops.push((x,y,speed)); } Self { drops } } }
impl Scene for Rain {
    fn name(&self) -> &str { "Rain" }
    fn update(&mut self, _t: f32, dt: f32) { for d in &mut self.drops { d.1 += d.2*dt; if d.1 > 1.0 { d.1 = -0.05; } } }
    fn draw(&self, c: &mut Canvas, _t: f32) { c.clear((5,8,15));
        for (x,y,_) in &self.drops { if *y >= 0.0 && *y < 1.0 { let cx = (*x*c.w as f32) as usize; let cy = (*y*c.h as f32) as usize;
            if cx < c.w && cy < c.h { c.set(cx,cy,'|',(120,150,190),(5,8,15)); if cy >= 1 { c.set(cx,cy-1,'/',(80,105,140),(5,8,15)); } } } } }
}

// ===== 8) AUDIO VIZ =====
struct AudioViz;
impl Scene for AudioViz {
    fn name(&self) -> &str { "Audio Visualizer" }
    fn draw(&self, c: &mut Canvas, t: f32) { c.clear((8,8,15)); let bars = 50; let bw = (c.w/bars).max(1);
        for b in 0..bars { let f = b as f32*0.15; let v = ((f+t*2.0).sin()*0.35+(f*0.7-t*3.1).sin()*0.25+0.7).clamp(0.05,1.0);
            let bar_h = (v*c.h as f32) as usize; let hue = (b as f32/bars as f32+t*0.1).fract(); let col = hsv(hue,0.9,0.9);
            for y in 0..bar_h { let yy = c.h-1-y; for dx in 0..bw { let x = b*bw+dx; if x < c.w { c.set(x,yy,' ',col,col); } } } } }
}

// ===== 9) DNA =====
struct Dna;
impl Scene for Dna {
    fn name(&self) -> &str { "DNA" }
    fn draw(&self, c: &mut Canvas, t: f32) { c.clear((0,0,0)); let cx = c.w as f32/2.0;
        for y in 0..c.h { let a = y as f32*0.15+t*1.8; let amp = (c.w as f32*0.20).min(28.0);
            let x1 = cx+a.sin()*amp; let x2 = cx+(a+std::f32::consts::PI).sin()*amp;
            let z1 = a.cos(); let z2 = (a+std::f32::consts::PI).cos();
            let c1 = hsv(0.55+z1*0.1,0.8,0.5+z1*0.5); let c2 = hsv(0.95+z2*0.1,0.8,0.5+z2*0.5);
            if y%3 == 0 { let s = x1 as i32; let e = x2 as i32; let (a_,b_) = if s<e {(s,e)} else {(e,s)};
                for rx in a_..=b_ { if rx >= 0 && (rx as usize) < c.w { let cell = c.get_mut(rx as usize,y); if cell.ch == ' ' { cell.ch = '-'; cell.fg = (50,50,90); } } } }
            if x1 >= 0.0 && (x1 as usize) < c.w { c.set(x1 as usize,y,'O',c1,(0,0,0)); }
            if x2 >= 0.0 && (x2 as usize) < c.w { c.set(x2 as usize,y,'O',c2,(0,0,0)); } } }
}

// ===== 10) TUNNEL =====
struct Tunnel;
impl Scene for Tunnel {
    fn name(&self) -> &str { "Tunnel" }
    fn draw(&self, c: &mut Canvas, t: f32) { let chars: Vec<char> = " .:-=+*#%@".chars().collect();
        let cx = c.w as f32/2.0; let cy = c.h as f32/2.0;
        for y in 0..c.h { for x in 0..c.w { let dx = x as f32-cx; let dy = (y as f32-cy)*2.0;
            let dist = (dx*dx+dy*dy).sqrt().max(1.0); let ang = dy.atan2(dx);
            let v = (25.0/dist+t*2.5+ang*3.0).sin(); let v = (v*0.5+0.5).clamp(0.0,1.0);
            let ch = chars[(v*8.5).min(8.0) as usize]; let col = hsv((ang/6.28+t*0.1).fract(),0.8,0.3+v*0.6);
            c.set(x,y,ch,col,(0,0,0)); } } }
}

// ===== .charbg YÜKLEYİCİ =====
#[derive(Deserialize)] struct CharbgFile { format: String, version: u32, name: String, #[serde(default)] author: Option<String>, #[serde(default="default_fps")] fps: f32, width: usize, height: usize, palette: Vec<String>, frames: Vec<CharbgFrame> }
fn default_fps() -> f32 { 15.0 }
#[derive(Deserialize)] struct CharbgFrame { chars: Vec<String>, colors: Vec<String> }
struct CustomScene { name: String, fps: f32, fw: usize, fh: usize, frames: Vec<Vec<Vec<Cell>>> }
impl Scene for CustomScene {
    fn name(&self) -> &str { &self.name }
    fn draw(&self, canvas: &mut Canvas, time: f32) { if self.frames.is_empty() { return; }
        let idx = ((time*self.fps) as usize)%self.frames.len(); let frame = &self.frames[idx];
        for y in 0..canvas.h { let fy = y*self.fh/canvas.h; for x in 0..canvas.w { let fx = x*self.fw/canvas.w;
            if let Some(cell) = frame.get(fy).and_then(|r| r.get(fx)) { canvas.set(x,y,cell.ch,cell.fg,cell.bg); } } } }
}
fn load_charbg(path: &Path) -> Result<Box<dyn Scene>, String> {
    let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let file: CharbgFile = serde_json::from_str(&txt).map_err(|e| format!("JSON: {e}"))?;
    if file.format != "charbg" { return Err("format != 'charbg'".into()); }
    if file.version != 1 { return Err(format!("desteklenmeyen sürüm: {}", file.version)); }
    if file.width == 0 || file.height == 0 { return Err("sıfır boyut".into()); }
    let pal: Vec<(u8,u8,u8)> = file.palette.iter().filter_map(|s| { let s = s.trim_start_matches('#');
        if s.len() != 6 { return None; } Some((u8::from_str_radix(&s[0..2],16).ok()?, u8::from_str_radix(&s[2..4],16).ok()?, u8::from_str_radix(&s[4..6],16).ok()?)) }).collect();
    let mut frames = Vec::with_capacity(file.frames.len());
    for f in &file.frames { let mut grid: Vec<Vec<Cell>> = Vec::with_capacity(file.height);
        for (y,row) in f.chars.iter().enumerate() { let crow = f.colors.get(y).map(|s| s.as_str()).unwrap_or("");
            let mut line = Vec::with_capacity(file.width);
            for (x,ch) in row.chars().take(file.width).enumerate() { let idx = crow.chars().nth(x).and_then(|c| c.to_digit(16)).unwrap_or(0) as usize;
                let fg = pal.get(idx).copied().unwrap_or((255,255,255)); line.push(Cell { ch, fg, bg: (0,0,0) }); }
            while line.len() < file.width { line.push(Cell { ch: ' ', fg: (0,0,0), bg: (0,0,0) }); } grid.push(line); }
        while grid.len() < file.height { grid.push(vec![Cell { ch: ' ', fg: (0,0,0), bg: (0,0,0) }; file.width]); } frames.push(grid); }
    Ok(Box::new(CustomScene { name: file.name, fps: if file.fps > 0.0 { file.fps } else { 15.0 }, fw: file.width, fh: file.height, frames }))
}

// ===== WORKERW =====
unsafe fn find_workerw() -> Option<HWND> {
    let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
    let mut _res: usize = 0;
    SendMessageTimeoutW(progman, 0x052C, WPARAM(0), LPARAM(0), SMTO_NORMAL, 1000, Some(&mut _res as *mut usize as *mut _));
    let mut workerw = HWND(std::ptr::null_mut());
    unsafe extern "system" fn enum_cb(top: HWND, lparam: LPARAM) -> BOOL {
        let shell = FindWindowExW(top, HWND(std::ptr::null_mut()), w!("SHELLDLL_DefView"), PCWSTR::null()).unwrap_or(HWND(std::ptr::null_mut()));
        if !shell.is_invalid() { let w = FindWindowExW(HWND(std::ptr::null_mut()), top, w!("WorkerW"), PCWSTR::null()).unwrap_or(HWND(std::ptr::null_mut()));
            if !w.is_invalid() { let out = lparam.0 as *mut HWND; *out = w; return FALSE; } } TRUE }
    let _ = EnumWindows(Some(enum_cb), LPARAM(&mut workerw as *mut HWND as isize));
    if workerw.is_invalid() { None } else { Some(workerw) }
}
fn attach_to_desktop(title: &str, sw: usize, sh: usize) {
    unsafe { let wide: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let hwnd = match FindWindowW(PCWSTR::null(), PCWSTR(wide.as_ptr())) { Ok(h) if !h.is_invalid() => h, _ => { eprintln!("[charbg] pencere bulunamadi"); return; } };
        let _ = ShowWindow(hwnd, SW_HIDE);
        match find_workerw() { Some(workerw) => { let _ = SetParent(hwnd, workerw);
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let new_style = (style & !(WS_POPUP.0|WS_CAPTION.0|WS_THICKFRAME.0|WS_SYSMENU.0))|WS_CHILD.0|WS_VISIBLE.0;
            SetWindowLongW(hwnd, GWL_STYLE, new_style as i32);
            let _ = SetWindowPos(hwnd, HWND_TOP, 0, 0, sw as i32, sh as i32, SWP_FRAMECHANGED|SWP_NOACTIVATE|SWP_SHOWWINDOW);
            println!("[charbg] masaüstüne yapıştırıldı"); }
            None => { eprintln!("[charbg] WorkerW yok - normal pencere"); let _ = ShowWindow(hwnd, SW_SHOW); } } }
}

// ===== HOTKEY =====
#[derive(Debug, Clone, Copy)] enum Hotkey { Next, Prev, Add, Quit }
fn start_hotkeys(tx: Sender<Hotkey>) {
    std::thread::spawn(move || unsafe { let hwnd = HWND(std::ptr::null_mut());
        let mods = HOT_KEY_MODIFIERS(MOD_CONTROL.0|MOD_ALT.0|MOD_SHIFT.0|MOD_NOREPEAT.0);
        let _ = RegisterHotKey(hwnd,1,mods,'N' as u32); let _ = RegisterHotKey(hwnd,2,mods,'P' as u32);
        let _ = RegisterHotKey(hwnd,3,mods,'A' as u32); let _ = RegisterHotKey(hwnd,4,mods,'Q' as u32);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND(std::ptr::null_mut()), 0, 0).as_bool() {
            if msg.message == WM_HOTKEY { let a = match msg.wParam.0 { 1 => Some(Hotkey::Next), 2 => Some(Hotkey::Prev), 3 => Some(Hotkey::Add), 4 => Some(Hotkey::Quit), _ => None };
                if let Some(a) = a { if tx.send(a).is_err() { break; } } } }
        let _ = UnregisterHotKey(hwnd,1); let _ = UnregisterHotKey(hwnd,2); let _ = UnregisterHotKey(hwnd,3); let _ = UnregisterHotKey(hwnd,4); });
}

// ===== MAIN =====
fn main() {
    let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as usize, GetSystemMetrics(SM_CYSCREEN) as usize) };
    println!("[charbg] ekran: {}x{}", sw, sh);
    let (tx, rx) = channel::<Hotkey>(); start_hotkeys(tx);
    let title = format!("charbg-{}", std::process::id());
    let mut win = Window::new(&title, sw, sh, WindowOptions { borderless: true, title: false, resize: false, ..Default::default() }).expect("Pencere acilamadi");
    win.set_target_fps(60);
    attach_to_desktop(&title, sw, sh);
    let mut canvas = Canvas::new((sw/CW).max(20), (sh/CH).max(10));
    let mut fb = vec![0u32; sw*sh];
    let mut scenes: Vec<Box<dyn Scene>> = vec![ Box::new(LetItHappen::new()), Box::new(Starfield::new()), Box::new(Matrix::new()), Box::new(Plasma), Box::new(Ocean), Box::new(Fire::new()), Box::new(Rain::new()), Box::new(AudioViz), Box::new(Dna), Box::new(Tunnel) ];
    let mut cur = 0usize; let mut hint_until = 5.0f32; let start = Instant::now(); let mut last = start; let mut running = true;
    while running && win.is_open() {
        let t = start.elapsed().as_secs_f32(); let now = Instant::now(); let dt = (now-last).as_secs_f32().min(0.1); last = now;
        loop { match rx.try_recv() { Ok(Hotkey::Next) => { cur = (cur+1)%scenes.len(); hint_until = t+3.0; }
            Ok(Hotkey::Prev) => { cur = if cur == 0 { scenes.len()-1 } else { cur-1 }; hint_until = t+3.0; }
            Ok(Hotkey::Add) => { if let Some(path) = rfd::FileDialog::new().add_filter("Character Background", &["charbg"]).pick_file() { match load_charbg(&path) { Ok(s) => { scenes.push(s); cur = scenes.len()-1; hint_until = t+4.0; } Err(e) => eprintln!("[charbg] yukleme hatasi: {e}") } } }
            Ok(Hotkey::Quit) => { running = false; } Err(TryRecvError::Empty) => break, Err(TryRecvError::Disconnected) => { running = false; break; } } }
        if win.is_key_down(Key::Escape) { running = false; }
        canvas.clear((0,0,0)); scenes[cur].update(t, dt); scenes[cur].draw(&mut canvas, t);
        if t < hint_until { let label = format!(" [{}]   Ctrl+Alt+Shift+N:sonraki  P:onceki  A:ekle  Q:cikis ", scenes[cur].name());
            for (i,ch) in label.chars().enumerate() { if i < canvas.w { let cell = canvas.get_mut(i,0); cell.ch = ch; cell.fg = (255,255,255); cell.bg = (25,25,40); } } }
        blit(&canvas, &mut fb, sw, sh);
        if let Err(e) = win.update_with_buffer(&fb, sw, sh) { eprintln!("[charbg] update hatasi: {e}"); break; }
    }
    println!("[charbg] kapaniyor");
}
