use base64::{engine::general_purpose::STANDARD, Engine as _};
use image::{ImageBuffer, ImageFormat, Rgba};
use std::io::Cursor;

/// 擷取目前主螢幕畫面並轉為 PNG Base64（合規邊界：僅擷取畫面，不讀取遊戲記憶體）
pub fn capture_primary_screen_base64() -> Result<(String, u32, u32), String> {
    let screens = screenshots::Screen::all().map_err(|e| format!("無法列舉螢幕: {}", e))?;
    let primary = screens
        .into_iter()
        .next()
        .ok_or_else(|| "找不到可用的顯示器".to_string())?;

    let captured = primary
        .capture()
        .map_err(|e| format!("螢幕擷取失敗: {}", e))?;

    let width = captured.width();
    let height = captured.height();
    let raw = captured.into_raw();

    let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(width, height, raw).ok_or("影像緩衝區轉換失敗")?;

    let mut png_bytes = Cursor::new(Vec::new());
    img.write_to(&mut png_bytes, ImageFormat::Png)
        .map_err(|e| format!("PNG 編碼失敗: {}", e))?;

    Ok((STANDARD.encode(png_bytes.into_inner()), width, height))
}

/// 從系統剪貼簿讀取圖片（例如玩家使用 Win+Shift+S 截圖後直接按擷取）
pub fn capture_clipboard_image_base64() -> Result<(String, usize, usize), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("無法開啟剪貼簿: {}", e))?;
    let img_data = clipboard
        .get_image()
        .map_err(|e| format!("剪貼簿中沒有圖片（請先用 Win+Shift+S 截圖）: {}", e))?;

    let width = img_data.width;
    let height = img_data.height;
    let rgba = img_data.bytes.into_owned();

    let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_raw(width as u32, height as u32, rgba).ok_or("剪貼簿影像轉換失敗")?;

    let mut png_bytes = Cursor::new(Vec::new());
    img.write_to(&mut png_bytes, ImageFormat::Png)
        .map_err(|e| format!("PNG 編碼失敗: {}", e))?;

    Ok((STANDARD.encode(png_bytes.into_inner()), width, height))
}
