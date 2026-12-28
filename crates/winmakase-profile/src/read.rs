//! Reading a line back.

/// A line of a profile log.
#[derive(Clone, Copy, Debug)]
pub struct Record<'a> {
    /// Microseconds on the shared clock.
    pub at: i64,
    pub piece: &'a str,
    pub event: &'a str,
    fields: &'a str,
}

impl<'a> Record<'a> {
    pub fn field(&self, key: &str) -> Option<&'a str> {
        let mut fields = self.fields.split(' ');
        fields.find_map(|field| field.strip_prefix(key)?.strip_prefix('='))
    }

    pub fn number(&self, key: &str) -> Option<i64> {
        self.field(key)?.parse().ok()
    }
}

/// None when it is not one, such as the end of a line cut short by a crash.
pub fn read(line: &str) -> Option<Record<'_>> {
    let mut parts = line.splitn(5, ' ');
    let _time = parts.next()?;
    Some(Record {
        at: parts.next()?.parse().ok()?,
        piece: parts.next()?,
        event: parts.next()?,
        fields: parts.next().unwrap_or(""),
    })
}
