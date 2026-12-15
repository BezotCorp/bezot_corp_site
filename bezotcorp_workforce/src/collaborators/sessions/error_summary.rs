const MAXIMUM_BYTES: usize = 2 * 1024;

pub(crate) struct ErrorSummary {
    text: String,
}

impl ErrorSummary {
    pub(crate) fn new(message: &str) -> Self {
        Self {
            text: Self::compact(message),
        }
    }

    pub(crate) fn into_string(self) -> String {
        self.text
    }

    fn compact(message: &str) -> String {
        if message.len() <= MAXIMUM_BYTES {
            return message.to_string();
        }

        let mut diagnostics = String::new();

        for line in message.lines() {
            let normalized = line.trim().to_ascii_lowercase();

            if normalized.contains("error")
                || normalized.contains("erreur")
                || normalized.contains("failed")
                || normalized.contains("fatal")
                || normalized.contains("panicked")
                || normalized.starts_with("-->")
            {
                diagnostics.push_str(line.trim());
                diagnostics.push('\n');

                if diagnostics.len() >= MAXIMUM_BYTES {
                    break;
                }
            }
        }

        if diagnostics.is_empty() {
            let mut start = message.len().saturating_sub(MAXIMUM_BYTES);

            while !message.is_char_boundary(start) {
                start += 1;
            }

            return message[start..].to_string();
        }

        let mut end = diagnostics.len().min(MAXIMUM_BYTES);

        while !diagnostics.is_char_boundary(end) {
            end -= 1;
        }

        diagnostics.truncate(end);

        diagnostics
    }
}
