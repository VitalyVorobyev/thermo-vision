/// A table with aligned columns, the first to the left and the others to the right. Empty cells at the end of a row may be
/// missing.
pub(crate) fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let header: Vec<String> = header.iter().map(|&cell| cell.to_owned()).collect();
    let all = || std::iter::once(&header).chain(rows);
    let width = |column: usize| {
        let cells = all().filter_map(|row| row.get(column));
        cells.map(|cell| cell.chars().count()).max().unwrap_or(0)
    };
    let widths: Vec<usize> = (0..header.len()).map(width).collect();
    let mut text = String::new();
    for row in all() {
        let mut line = String::from("  ");
        for (column, (cell, &width)) in row.iter().zip(&widths).enumerate() {
            line += &match column {
                0 => format!("{cell:<width$}"),
                _ => format!("  {cell:>width$}"),
            };
        }
        text += line.trim_end();
        text.push('\n');
    }
    text
}

/// A number with a sign. What rounds to zero has none.
pub(crate) fn signed(value: f64, digits: usize) -> String {
    let text = format!("{value:+.digits$}");
    if text.contains(|digit: char| ('1'..='9').contains(&digit)) {
        text
    } else {
        text[1..].to_owned()
    }
}

/// Metres as micrometres.
pub(crate) fn micrometres(value: f64) -> String {
    signed(value * 1e6, 1)
}

/// A time in the largest unit that needs no decimals.
pub(crate) fn time(seconds: f64) -> String {
    for (unit, name) in [(3600.0, "h"), (60.0, "min")] {
        if seconds != 0.0 && seconds % unit == 0.0 {
            return format!("{} {name}", seconds / unit);
        }
    }
    format!("{seconds} s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(signed(-0.04, 1), "0.0");
        assert_eq!(signed(0.04, 1), "0.0");
        assert_eq!(signed(-0.06, 1), "-0.1");
        assert_eq!(signed(10.0, 2), "+10.00");
        assert_eq!(micrometres(-2.985e-4), "-298.5");
    }

    #[test]
    fn times() {
        let shown = [0.0, 0.5, 60.0, 90.0, 3600.0, 5400.0, -60.0].map(time);
        assert_eq!(
            shown,
            ["0 s", "0.5 s", "1 min", "90 s", "1 h", "90 min", "-1 min"]
        );
    }

    #[test]
    fn columns_line_up() {
        let rows = [
            vec!["a".to_owned(), "1".to_owned(), "µµ".to_owned()],
            vec!["longer".to_owned()],
        ];
        let text = table(&["", "head", "x"], &rows);
        assert_eq!(text, "          head   x\n  a          1  µµ\n  longer\n");
    }
}
