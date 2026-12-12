#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Identifier(String),
    Integer(i64),
    Float(f64),
    String(String),

    Fn,
    Let,
    If,
    Else,
    For,
    In,
    While,
    Return,
    True,
    False,

    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    Power,

    Equal,
    EqualEqual,
    NotEqual,
    Greater,
    Less,
    GreaterEqual,
    LessEqual,

    And,
    Or,
    Not,

    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    Range,
    Colon,
    Semicolon,
    Arrow,

    Par,
    Gpu,
    Model,
    Tensor,
    MatMul,

    Eof,
}

pub struct Lexer<'a> {
    source: &'a str,
    position: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            position: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.position).copied()
    }

    fn peek_next(&self) -> Option<u8> {
        self.source.as_bytes().get(self.position + 1).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let current = self.peek()?;
        self.position += 1;
        Some(current)
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn skip_whitespace(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_ascii_whitespace() => {
                    self.advance();
                }

                Some(b'/') if self.peek_next() == Some(b'/') => {
                    while let Some(c) = self.peek() {
                        if c == b'\n' {
                            break;
                        }

                        self.advance();
                    }
                }

                _ => break,
            }
        }
    }

    fn read_identifier(&mut self) -> Token {
        let start = self.position;

        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || c == b'_' {
                self.advance();
            } else {
                break;
            }
        }

        let word = &self.source[start..self.position];

        match word {
            "fn" => Token::Fn,
            "let" => Token::Let,
            "if" => Token::If,
            "else" => Token::Else,
            "for" => Token::For,
            "in" => Token::In,
            "while" => Token::While,
            "return" => Token::Return,
            "true" => Token::True,
            "false" => Token::False,

            "par" => Token::Par,
            "gpu" => Token::Gpu,
            "model" => Token::Model,
            "tensor" => Token::Tensor,

            "and" => Token::And,
            "or" => Token::Or,
            "not" => Token::Not,

            _ => Token::Identifier(word.to_string()),
        }
    }

    fn read_number(&mut self) -> Result<Token, String> {
        let start = self.position;

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.advance();
            } else {
                break;
            }
        }

        let mut is_float = false;

        if self.peek() == Some(b'.') && self.peek_next().is_some_and(|c| c.is_ascii_digit()) {
            is_float = true;
            self.advance();

            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        let number = &self.source[start..self.position];

        if is_float {
            let value = number
                .parse::<f64>()
                .map_err(|_| format!("Invalid float: {}", number))?;

            Ok(Token::Float(value))
        } else {
            let value = number
                .parse::<i64>()
                .map_err(|_| format!("Invalid integer: {}", number))?;

            Ok(Token::Integer(value))
        }
    }

    fn read_string(&mut self) -> Result<Token, String> {
        let start = self.position;

        self.advance();

        let mut value = String::new();

        while let Some(c) = self.peek() {
            match c {
                b'"' => {
                    self.advance();
                    return Ok(Token::String(value));
                }

                b'\\' => {
                    self.advance();

                    match self.advance() {
                        Some(b'n') => value.push('\n'),
                        Some(b't') => value.push('\t'),
                        Some(b'r') => value.push('\r'),
                        Some(b'"') => value.push('"'),
                        Some(b'\\') => value.push('\\'),

                        Some(_) => {
                            return Err(format!("Invalid escape at byte {}", self.position - 1));
                        }

                        None => {
                            return Err("Incomplete escape sequence".to_string());
                        }
                    }
                }

                _ => {
                    let character = self.source[self.position..]
                        .chars()
                        .next()
                        .ok_or("Invalid character")?;

                    value.push(character);
                    self.position += character.len_utf8();
                }
            }
        }

        Err(format!("Unterminated string at byte {}", start))
    }

    pub fn next_token(&mut self) -> Result<Token, String> {
        self.skip_whitespace();

        let current = match self.peek() {
            Some(c) => c,
            None => return Ok(Token::Eof),
        };

        if current.is_ascii_alphabetic() || current == b'_' {
            return Ok(self.read_identifier());
        }

        if current.is_ascii_digit() {
            return self.read_number();
        }

        if current == b'"' {
            return self.read_string();
        }

        let start = self.position;
        self.advance();

        let token = match current {
            b'+' => Token::Plus,
            b'-' => Token::Minus,
            b'/' => Token::Divide,
            b'%' => Token::Modulo,
            b'@' => Token::MatMul,

            b'*' => {
                if self.consume(b'*') {
                    Token::Power
                } else {
                    Token::Multiply
                }
            }

            b'=' => {
                if self.consume(b'=') {
                    Token::EqualEqual
                } else if self.consume(b'>') {
                    Token::Arrow
                } else {
                    Token::Equal
                }
            }

            b'!' => {
                if self.consume(b'=') {
                    Token::NotEqual
                } else {
                    Token::Not
                }
            }

            b'>' => {
                if self.consume(b'=') {
                    Token::GreaterEqual
                } else {
                    Token::Greater
                }
            }

            b'<' => {
                if self.consume(b'=') {
                    Token::LessEqual
                } else {
                    Token::Less
                }
            }

            b'&' => {
                if self.consume(b'&') {
                    Token::And
                } else {
                    return Err(format!("Expected && at byte {}", start));
                }
            }

            b'|' => {
                if self.consume(b'|') {
                    Token::Or
                } else {
                    return Err(format!("Expected || at byte {}", start));
                }
            }

            b'(' => Token::LeftParen,
            b')' => Token::RightParen,
            b'{' => Token::LeftBrace,
            b'}' => Token::RightBrace,
            b'[' => Token::LeftBracket,
            b']' => Token::RightBracket,

            b',' => Token::Comma,
            b':' => Token::Colon,
            b';' => Token::Semicolon,

            b'.' => {
                if self.consume(b'.') {
                    Token::Range
                } else {
                    Token::Dot
                }
            }

            _ => {
                let character = self.source[start..].chars().next().unwrap();

                self.position = start + character.len_utf8();

                return Err(format!(
                    "Unexpected character '{}' at byte {}",
                    character, start
                ));
            }
        };

        Ok(token)
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        loop {
            let token = self.next_token()?;

            if token == Token::Eof {
                tokens.push(Token::Eof);
                break;
            }

            tokens.push(token);
        }

        Ok(tokens)
    }
}
