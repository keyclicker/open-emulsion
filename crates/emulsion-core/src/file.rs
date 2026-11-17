//! Image files written a row at a time: the picture is never held
//! whole, as floats or as code values.
//!
//! The command line and the page write their PNG files here, so a
//! render saved by either is the same file.

use std::cell::RefCell;
use std::io::{self, Write};
use std::mem;
use std::rc::Rc;

use crate::image::{Pixel, Rows, quantized};

/// Compression of a [`Png16`] file: zlib's fastest level.
///
/// 16 bits of a film render are mostly grain, and grain does not
/// compress: a 24 MP render is 144 MB raw, 136 MB at this level and at
/// level 6 alike, but this level takes 0.4 s against 2.5 s. fdeflate
/// (the `image` crate's default) makes 163 MB of it streamed; whole, it
/// falls back to storing the rows raw, which takes the whole stream to
/// decide.
const DEFLATE: png::DeflateCompression = png::DeflateCompression::Level(1);

/// Bytes of image data per IDAT chunk.
const IDAT_BYTES: usize = 256 << 10;

/// Encoded RGB as a 16-bit PNG file, written as its [`Rows`] come:
/// the header at [`Rows::start`], the end at [`Png16::finish`].
pub struct Png16<W: Write + 'static> {
    state: State<W>,
    /// The row being written, as PNG wants it: big-endian samples.
    bytes: Vec<u8>,
}

/// Where a [`Png16`] is.
enum State<W: Write + 'static> {
    /// Not started: the file as it was given.
    Waiting(W),
    /// Header written, rows going in.
    Writing {
        stream: png::StreamWriter<'static, Shared<W>>,
        file: Shared<W>,
    },
    /// Between the two, or after a header that failed.
    Gone,
}

impl<W: Write + 'static> Png16<W> {
    /// A PNG file to be written into `file`.
    pub fn new(file: W) -> Self {
        Self {
            state: State::Waiting(file),
            bytes: Vec::new(),
        }
    }

    /// End the file, once every row is in, and give it back flushed.
    ///
    /// # Panics
    ///
    /// If the file was never started.
    pub fn finish(self) -> Result<W, png::EncodingError> {
        let State::Writing { stream, file } = self.state else {
            panic!("a PNG file finished before it started");
        };

        // `png` writes the last chunk as it drops its writer, here
        stream.finish()?;

        let kept = Rc::into_inner(file.0)
            .expect("`png` has let go of the file")
            .into_inner();
        if let Some(error) = kept.error {
            return Err(error.into());
        }

        let mut file = kept.file;
        file.flush()?;

        Ok(file)
    }
}

impl<W: Write + 'static> Rows for Png16<W> {
    type Error = png::EncodingError;

    /// Write the header.
    ///
    /// # Panics
    ///
    /// If the file was started already.
    fn start(
        &mut self,
        width: usize,
        height: usize,
    ) -> Result<(), png::EncodingError> {
        let State::Waiting(file) = mem::replace(&mut self.state, State::Gone)
        else {
            panic!("a PNG file started twice");
        };
        let file = Shared::new(file);

        let mut encoder =
            png::Encoder::new(file.clone(), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Sixteen);
        encoder.set_deflate_compression(DEFLATE);
        encoder.set_filter(png::Filter::Adaptive);

        let stream = encoder
            .write_header()?
            .into_stream_writer_with_size(IDAT_BYTES)?;

        self.state = State::Writing { stream, file };
        Ok(())
    }

    /// Write the next row.
    ///
    /// # Panics
    ///
    /// If the file was not started.
    fn row(&mut self, pixels: &[Pixel]) -> Result<(), png::EncodingError> {
        let State::Writing { stream, .. } = &mut self.state else {
            panic!("a PNG row before the PNG header");
        };

        self.bytes.clear();
        self.bytes.extend(
            quantized(pixels, 65535.0).flat_map(|v| (v as u16).to_be_bytes()),
        );

        stream.write_all(&self.bytes)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------
// The file, shared with `png`
// ---------------------------------------------------------------------

/// A file `png`'s stream writer writes and [`Png16`] gets back.
///
/// The stream writer keeps its file to the end and writes the last
/// chunk as it drops it, where an error has nowhere to go: the first
/// one is kept here instead, for [`Png16::finish`].
struct Shared<W>(Rc<RefCell<Kept<W>>>);

/// What a [`Shared`] file holds.
struct Kept<W> {
    file: W,
    error: Option<io::Error>,
}

impl<W> Shared<W> {
    /// `file`, about to be shared.
    fn new(file: W) -> Self {
        Self(Rc::new(RefCell::new(Kept { file, error: None })))
    }
}

/// Another handle on the same file.
impl<W> Clone for Shared<W> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<W: Write> Write for Shared<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let kept = &mut *self.0.borrow_mut();

        kept.file
            .write(bytes)
            .inspect_err(|error| kept.remember(error))
    }

    fn flush(&mut self) -> io::Result<()> {
        let kept = &mut *self.0.borrow_mut();

        kept.file.flush().inspect_err(|error| kept.remember(error))
    }
}

impl<W> Kept<W> {
    /// Keep a copy of `error` if it is the first.
    fn remember(&mut self, error: &io::Error) {
        self.error.get_or_insert_with(|| {
            io::Error::new(error.kind(), error.to_string())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Image;

    /// Chunk types of a PNG file, in order.
    fn chunks(file: &[u8]) -> Vec<[u8; 4]> {
        let mut rest = file.strip_prefix(b"\x89PNG\r\n\x1a\n").unwrap();
        let mut kinds = Vec::new();

        while !rest.is_empty() {
            let length = u32::from_be_bytes(rest[..4].try_into().unwrap());
            kinds.push(rest[4..8].try_into().unwrap());
            rest = &rest[12 + length as usize..];
        }

        kinds
    }

    /// Noise, enough to fill several chunks, some values out of range.
    fn noise() -> Image {
        Image::from_fn(613, 211, |x, y| {
            let hash = (x * 7919 + y * 104_729) as u32;
            let noise = hash.wrapping_mul(2_654_435_761) as f32 / 4.3e9;
            [noise * 1.1 - 0.05, x as f32 / 613.0, (y % 7) as f32 / 6.0]
        })
    }

    /// A file written a row at a time holds the 16-bit samples, bit
    /// for bit, in several chunks, and ends.
    #[test]
    fn rows_make_a_whole_file() {
        let image = noise();
        let mut png = Png16::new(Vec::new());
        image.write_rows(&mut png).unwrap();
        let file = png.finish().unwrap();

        let kinds = chunks(&file);
        assert_eq!(kinds.first(), Some(b"IHDR"));
        assert!(kinds.iter().filter(|k| *k == b"IDAT").count() > 1);
        assert_eq!(kinds.last(), Some(b"IEND"));

        let mut reader = png::Decoder::new(io::Cursor::new(&file))
            .read_info()
            .unwrap();
        let mut decoded = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut decoded).unwrap();
        assert_eq!((info.width, info.height), (613, 211));
        assert_eq!(info.bit_depth, png::BitDepth::Sixteen);

        let written = quantized(&image.pixels, 65535.0)
            .flat_map(|v| (v as u16).to_be_bytes());
        assert!(decoded.iter().copied().eq(written));
    }

    /// A file short of rows is an error, not a truncated file.
    #[test]
    fn missing_rows_are_an_error() {
        let image = noise();
        let mut png = Png16::new(Vec::new());
        png.start(image.width, image.height + 1).unwrap();
        for row in image.pixels.chunks(image.width) {
            png.row(row).unwrap();
        }

        assert!(png.finish().is_err());
    }

    /// The file's own errors come back, the last chunk's included.
    #[test]
    fn file_errors_come_back() {
        /// A file that takes `room` bytes, then fails.
        struct Full {
            room: usize,
        }

        impl Write for Full {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if bytes.len() > self.room {
                    return Err(io::Error::other("full"));
                }

                self.room -= bytes.len();
                Ok(bytes.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        let image = Image::new(4, 4, [0.5; 3]);
        let size = {
            let mut png = Png16::new(Vec::new());
            image.write_rows(&mut png).unwrap();
            png.finish().unwrap().len()
        };

        // Room for all but the end chunk (12 bytes), written on drop
        let mut png = Png16::new(Full { room: size - 1 });
        image.write_rows(&mut png).unwrap();
        let error = png.finish().err().expect("the end did not fit");
        assert!(error.to_string().contains("full"));
    }
}
