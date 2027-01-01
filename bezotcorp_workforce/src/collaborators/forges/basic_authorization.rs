const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) struct BasicAuthorization {
    credentials: String,
}

impl BasicAuthorization {
    pub(crate) fn new(username: &str, token: &str) -> Self {
        Self {
            credentials: format!("{username}:{token}"),
        }
    }

    pub(crate) fn header_line(&self) -> String {
        format!(
            "Authorization: Basic {}",
            Self::encode(self.credentials.as_bytes()),
        )
    }

    fn encode(input: &[u8]) -> String {
        let mut output = String::with_capacity(input.len().div_ceil(3) * 4);

        for chunk in input.chunks(3) {
            let first = chunk[0];
            let second = chunk.get(1).copied();
            let third = chunk.get(2).copied();

            output.push(TABLE[(first >> 2) as usize] as char);

            let value = ((first & 0b0000_0011) << 4) | (second.unwrap_or(0) >> 4);
            output.push(TABLE[value as usize] as char);

            match second {
                Some(second) => {
                    let value = ((second & 0b0000_1111) << 2) | (third.unwrap_or(0) >> 6);
                    output.push(TABLE[value as usize] as char);
                }
                None => output.push('='),
            }

            match third {
                Some(third) => output.push(TABLE[(third & 0b0011_1111) as usize] as char),
                None => output.push('='),
            }
        }

        output
    }
}
