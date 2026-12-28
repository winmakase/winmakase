//! What can be read on the screen: `omarchy-capture-text`, `omarchy-capture-color` and,
//! for codes, `omarchy-capture-qr`.
//!
//! Neither picture nor text gets anywhere but to the clipboard.

use rqrr::PreparedImage;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::{OcrEngine, OcrLine};
use windows::Storage::Streams::DataWriter;

use crate::marked::{self, Picture, Piece};
use crate::{Outcome, clipboard, i18n, launch, notify, out};

/// The letters of a language that puts no spaces between them.
fn stands_alone(letter: char) -> bool {
    matches!(letter, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

/// Windows takes each Chinese or Japanese letter for a word.
fn joined(words: impl IntoIterator<Item = String>) -> String {
    let mut line = String::new();
    for word in words {
        let alone = |letter: Option<char>| letter.is_some_and(stands_alone);
        if !line.is_empty() && !(alone(line.chars().last()) && alone(word.chars().next())) {
            line.push(' ');
        }
        line.push_str(&word);
    }
    line
}

/// Text of the usual size on a screen, twice as large, is read with fewer mistakes.
const TIMES: f64 = 2.0;

/// The text on a picture, read by Windows in the user's languages.
fn read(engine: &OcrEngine, picture: &Picture) -> windows::core::Result<String> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(&picture.pixels)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        picture.width,
        picture.height,
    )?;
    let lines = engine.RecognizeAsync(&bitmap)?.get()?.Lines()?;
    let line = |line: OcrLine| {
        let words = line.Words()?;
        let words: windows::core::Result<Vec<_>> = words
            .into_iter()
            .map(|word| Ok(word.Text()?.to_string()))
            .collect();
        Ok(joined(words?))
    };
    let lines: windows::core::Result<Vec<_>> = lines.into_iter().map(line).collect();
    Ok(lines?.join("\r\n"))
}

/// Whether a wrong letter would do harm: in code, paths and addresses, which Windows also
/// reads worst.
fn is_exacting(text: &str) -> bool {
    text.contains(['/', '\\', '_', '=', '{', '}', '<', '>', '|', '$', '@'])
}

/// `omarchy-capture-text`
pub fn text(_: &[String]) -> Outcome {
    if launch::dry_run("read text from the screen") {
        return Ok(0);
    }
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else {
        let none = "Windows reads none of your languages from a picture";
        let more = "Adding one that it reads, such as English, brings that along.";
        let _ = notify::point_to_settings("󰴑", none, more, "ms-settings:regionlanguage");
        return Ok(1);
    };
    let read = |piece: Piece| {
        let wrong = |error: windows::core::Error| error.message();
        let most = OcrEngine::MaxImageDimension().map_err(wrong)?;
        let times = TIMES.min(f64::from(most) / f64::from(piece.longest_side()));
        read(&engine, &piece.picture(times)?).map_err(wrong)
    };
    let text = match marked::pick().and_then(|piece| piece.map(read).transpose()) {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(0),
        Err(error) => {
            notify::failure("The text can't be read", &error);
            return Err(error);
        }
    };
    if text.is_empty() {
        let _ = notify::deliver("󰴑", "No text found", "", "normal");
        return Ok(1);
    }
    clipboard::copy(&text, false)?;
    let copied = i18n::text("capture.textCopied", &[]);
    let more = if is_exacting(&text) {
        "Look it over: in code and addresses a letter or two is often wrong."
    } else {
        ""
    };
    let _ = notify::deliver("󰴑", &copied, more, "normal");
    Ok(0)
}

/// `omarchy-capture-color`, which is `hyprpicker -a`: copies a point's color and prints it.
pub fn color(_: &[String]) -> Outcome {
    if launch::dry_run("pick a color from the screen") {
        return Ok(0);
    }
    let picked = marked::point().inspect_err(|error| {
        notify::failure("The color can't be read", error);
    })?;
    if let Some(color) = picked {
        clipboard::copy(&color, false)?;
        out::say(color);
    }
    Ok(0)
}

/// What the QR codes on a picture say, one line for each, as `zbarimg --raw` does.
fn codes(picture: &Picture) -> String {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let light = |x: usize, y: usize| {
        let at = (y * width + x) * 4;
        let [blue, green, red] = [0, 1, 2].map(|part| u32::from(picture.pixels[at + part]));
        ((blue + 6 * green + 3 * red) / 10) as u8
    };
    // On a dark page a code may be drawn the other way round.
    [0, 255]
        .into_iter()
        .map(|flip| {
            let mut image =
                PreparedImage::prepare_from_greyscale(width, height, |x, y| light(x, y) ^ flip);
            let grids = image.detect_grids();
            let said = grids.iter().filter_map(|grid| {
                let mut said = Vec::new();
                grid.decode_to(&mut said).ok()?;
                // A code that doesn't say how its letters are written has them one byte
                // each, but most have them as UTF-8 and don't say so.
                Some(String::from_utf8(said).unwrap_or_else(|error| {
                    error
                        .as_bytes()
                        .iter()
                        .map(|byte| char::from(*byte))
                        .collect()
                }))
            });
            said.collect::<Vec<_>>().join("\r\n")
        })
        .find(|said| !said.is_empty())
        .unwrap_or_default()
}

/// `omarchy-capture-qr`
///
/// What a code says is often a secret. It is copied with the marks for one, and neither
/// printed nor shown.
pub fn qr(_: &[String]) -> Outcome {
    if launch::dry_run("read a QR code from the screen") {
        return Ok(0);
    }
    let said = match marked::pick().and_then(|piece| piece.map(|it| it.picture(1.0)).transpose()) {
        Ok(Some(picture)) => codes(&picture),
        Ok(None) => return Ok(0),
        Err(error) => {
            notify::failure("The code can't be read", &error);
            return Err(error);
        }
    };
    if said.is_empty() {
        let [none, help] = ["capture.qrNone", "capture.qrHelp"].map(|id| i18n::text(id, &[]));
        let _ = notify::deliver("󰐲", &none, &help, "critical");
        return Ok(1);
    }
    clipboard::copy(&said, true)?;
    let copied = i18n::text("capture.qrCopied", &[]);
    let _ = notify::deliver("󰐲", &copied, "", "normal");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_that_need_a_space_get_one() {
        let line = |words: &[&str]| joined(words.iter().map(|word| (*word).to_owned()));
        assert_eq!(line(&["Save", "as", "…"]), "Save as …");
        assert_eq!(line(&["設", "定", "を", "開", "く"]), "設定を開く");
        assert_eq!(line(&["Windows", "の", "設", "定"]), "Windows の設定");
    }

    #[test]
    fn code_and_addresses_are_to_be_looked_over() {
        // What Windows made of `foo_bar("a-b", 0x1F);`, a path and a sentence.
        assert!(is_exacting("let x = DxIF);"));
        assert!(is_exacting("C: \\Users https://example.com/a?b=l"));
        assert!(!is_exacting("The quick brown fox, 1234.50 USD"));
    }

    /// "https://omarchy.org", as another program draws it.
    const CODE: [&str; 25] = [
        "#######.##.#.#....#######",
        "#.....#...##.#..#.#.....#",
        "#.###.#.#..####...#.###.#",
        "#.###.#..#######..#.###.#",
        "#.###.#....#.##...#.###.#",
        "#.....#.##.####...#.....#",
        "#######.#.#.#.#.#.#######",
        "..........##..###........",
        "#.#...##..##.##.#..#..#.#",
        "#...#..#####.#.#..##.#.##",
        "#..##.#.....#..#.....##.#",
        ".##.#....#..##...#.###...",
        "#...#.###.####....##....#",
        "..###..#..#.#..##.##...##",
        "###.#.#...#.#######..##.#",
        "..###..###.##.#..#.###...",
        "##.#..##.#...##.#####..#.",
        "........##...##.#...#...#",
        "#######.####....#.#.#...#",
        "#.....#..#...#.##...#..##",
        "#.###.#...####.######..##",
        "#.###.#..#..#..###..#.##.",
        "#.###.#.#.#.#####..###.##",
        "#.....#...###.#.#..##....",
        "#######.###..##.##...#..#",
    ];

    /// The code with `edge` points around it and `size` points for each of its squares.
    fn drawn(size: usize, edge: usize, dark: u8, light: u8) -> Picture {
        let side = CODE.len() * size + 2 * edge;
        let mut pixels = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let square = |at: usize| at.checked_sub(edge).map(|at| at / size);
                let row = square(y).and_then(|row| CODE.get(row));
                let square = row.and_then(|row| row.as_bytes().get(square(x)?));
                let shade = if square == Some(&b'#') { dark } else { light };
                pixels.extend([shade, shade, shade, 0]);
            }
        }
        Picture {
            width: side as i32,
            height: side as i32,
            pixels,
        }
    }

    #[test]
    fn a_code_is_read_however_it_is_drawn_and_marked() {
        for (size, edge, dark, light) in [
            (4, 20, 0, 255),
            // Marked with no room to spare.
            (4, 1, 0, 255),
            // As dark pages draw it.
            (4, 20, 230, 30),
            (2, 8, 0, 255),
            (12, 60, 40, 250),
        ] {
            let said = codes(&drawn(size, edge, dark, light));
            assert_eq!(said, "https://omarchy.org", "{size} {edge} {dark} {light}");
        }
    }
}
