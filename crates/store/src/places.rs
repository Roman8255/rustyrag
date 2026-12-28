//! Where the text of a passage stands on its page, kept as plain numbers in one column:
//! `from to x0 y0 x1 y1` for each place, places set apart by semicolons.
use rustyrag_core::{Area, Place};

pub(crate) fn write(places: &[Place]) -> Option<String> {
    let one = |p: &Place| {
        let a = p.area;
        format!("{} {} {} {} {} {}", p.from, p.to, a.x0, a.y0, a.x1, a.y1)
    };
    (!places.is_empty()).then(|| places.iter().map(one).collect::<Vec<_>>().join(";"))
}

/// A part that cannot be read is left out: a highlight is never worth an error.
pub(crate) fn read(column: &str) -> Vec<Place> {
    let one = |part: &str| {
        let mut n = part.split(' ');
        let (from, to) = (n.next()?.parse().ok()?, n.next()?.parse().ok()?);
        let mut side = || n.next()?.parse::<f32>().ok();
        let area = Area {
            x0: side()?,
            y0: side()?,
            x1: side()?,
            y1: side()?,
        };
        Some(Place { from, to, area })
    };
    column.split(';').filter_map(one).collect()
}

pub(crate) fn column(column: Option<String>) -> Vec<Place> {
    column.map_or_else(Vec::new, |c| read(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_come_back_as_written() {
        let places = [Place {
            from: 3,
            to: 40,
            area: Area {
                x0: 0.0735,
                y0: 0.1,
                x1: 0.911,
                y1: 1.0,
            },
        }];
        assert_eq!(read(&write(&places).unwrap()), places);
        assert_eq!(write(&[]), None);
        assert!(read("x;1 2 3").is_empty());
    }
}
