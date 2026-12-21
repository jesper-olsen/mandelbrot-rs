use clap::Parser;
use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use num::Complex;
use rayon::prelude::*;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::str::FromStr;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    #[arg(long, default_value_t = 0)]
    /// Number of threads to use (0 = auto)
    pub threads: usize,

    #[arg(short, long="dim", default_value_t = String::from("1000,750"))]
    /// Pixel dimensions (width,height)
    d: String,

    #[arg(short, long="xrange", default_value_t = String::from("-1.20,-1.0"))]
    /// X-axis range: min,max
    x: String,

    #[arg(short, long="yrange", default_value_t = String::from("0.20,0.35"))]
    /// Y-axis range: min,max
    y: String,

    #[arg(long, default_value_t = false)]
    /// Output a gnuplot data file instead of a PNG image
    gnuplot: bool,
}

/// Calculates the escape time for a point c in the complex plane.
fn escape_time(c: Complex<f64>, limit: u8) -> u8 {
    let mut z = Complex { re: 0.0, im: 0.0 };
    for i in 0..limit {
        if z.norm_sqr() > 4.0 {
            return i;
        }
        z = z * z + c;
    }
    limit
}

/// Writes the pixel buffer to a PNG file.
fn write_image(
    filename: &str,
    pixels: &[u8],
    bounds: (usize, usize),
) -> Result<(), image::ImageError> {
    println!("Saving PNG output to {filename}");
    let output = File::create(filename)?;
    let encoder = PngEncoder::new(output);
    encoder.write_image(
        pixels,
        bounds.0 as u32,
        bounds.1 as u32,
        ExtendedColorType::L8,
    )?;
    Ok(())
}

/// Writes the pixel buffer as a gnuplot-compatible matrix to stdout.
//fn write_gnuplot_data(pixels: &[u8], bounds: (usize, usize)) -> io::Result<()> {
//    let (width, _) = bounds;
//    let stdout = io::stdout();
//    let mut handle = BufWriter::with_capacity(65536, stdout.lock());
//
//    for row in pixels.chunks(width).rev() {
//        // Handle first element separately to manage commas
//        if let Some((first, rest)) = row.split_first() {
//            write!(handle, "{first}")?;
//            for p in rest {
//                write!(handle, ", {p}")?;
//            }
//        }
//        writeln!(handle)?;
//    }
//
//    Ok(())
//}

/// Writes the pixel buffer as a gnuplot-compatible matrix to stdout.
fn write_gnuplot_data(pixels: &[u8], bounds: (usize, usize)) -> io::Result<()> {
    let (width, _) = bounds;
    let mut handle = io::stdout().lock();
    let mut line = Vec::with_capacity(width * 5 + 1);

    for row in pixels.chunks(width).rev() {
        line.clear();
        for (x, &p) in row.iter().enumerate() {
            if x > 0 {
                line.extend_from_slice(b", ");
            }
            if p >= 100 {
                line.push(b'0' + p / 100);
            }
            if p >= 10 {
                line.push(b'0' + p / 10 % 10);
            }
            line.push(b'0' + p % 10);
        }
        line.push(b'\n');
        handle.write_all(&line)?;
    }

    handle.flush()
}

/// Helper function to parse a pair and exit on error.
fn parse_pair<T: FromStr>(s: &str, label: &str) -> (T, T) {
    match parse_number_pair::<T>(s, ',') {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("Error parsing {label}: {msg}");
            std::process::exit(1);
        }
    }
}

/// Parses a string like "1.0,2.5" into a pair of numbers.
fn parse_number_pair<T: FromStr>(s: &str, separator: char) -> Result<(T, T), String> {
    let mut iter = s.split(separator);
    let first = iter
        .next()
        .ok_or("Missing first value")?
        .parse::<T>()
        .map_err(|_| "Invalid number")?;
    let second = iter
        .next()
        .ok_or("Missing second value")?
        .parse::<T>()
        .map_err(|_| "Invalid number")?;

    if iter.next().is_some() {
        return Err("Too many values".to_string());
    }
    Ok((first, second))
}

fn main() {
    let args = Args::parse();

    // Initialize Rayon if a specific thread count is requested
    if args.threads > 0 {
        rayon::ThreadPoolBuilder::new()
            .num_threads(args.threads)
            .build_global()
            .map_err(|e| {
                eprintln!("Warning: Could not set thread count: {e}");
            })
            .ok();
        eprintln!("Rayon initialized with {} thread(s)", args.threads);
    } else {
        eprintln!("Rayon using default thread count (logical cores)");
    }

    let (width, height) = parse_pair::<usize>(&args.d, "dimensions");
    let (xmin, xmax) = parse_pair::<f64>(&args.x, "xrange");
    let (ymin, ymax) = parse_pair::<f64>(&args.y, "yrange");
    let ll = Complex { re: xmin, im: ymin };
    let ur = Complex { re: xmax, im: ymax };

    let fheight = ur.im - ll.im;
    let fwidth = ur.re - ll.re;

    let mut pixels = vec![0u8; width * height];
    pixels
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(y, band)| {
            let im = ur.im - y as f64 * fheight / height as f64;
            for x in 0..width {
                let re = ll.re + x as f64 * fwidth / width as f64;
                let c = Complex { re, im };
                band[x] = 255 - escape_time(c, 255);
            }
        });

    if args.gnuplot {
        write_gnuplot_data(&pixels, (width, height)).expect("Error writing gnuplot data");
    } else {
        write_image("mandelbrot.png", &pixels, (width, height)).expect("Error writing PNG file");
    }
}
