use std::iter::Peekable;
use std::str::Chars;
use crate::ast::VibhaktiCase;

#[allow(dead_code)]
#[derive(Debug, PartialEq, Clone)]

pub enum TokenType {
    // Keywords
    KeywordAstu,    // अस्तु (Let)
    KeywordBhavatu, // भवतु (Var)
    KeywordKarma,   // कर्म (Function)
    KeywordSanrachana, // संरचना (Struct)
    KeywordPhalam,  // फलम् (Return)
    
    KeywordYadi,    // यदि (If)
    KeywordTarhi,   // तर्हि (Then)
    KeywordAnyatha, // अन्यथा (Else)
    KeywordYavat,   // यावत् (While)
    KeywordParyantam, // पर्यन्तम् (For)
    KeywordViram,   // विराम (Break)
    KeywordAnuvart, // अनुवर्त (Continue)
    KeywordDosha,   // दोष (Error)
    
    // Panini++ Keywords
    KeywordSutra,   // सूत्र (Def)
    KeywordIti,     // इति (End Block)
    KeywordVada,    // वद (Print/Speak)
    KeywordPratyaya,// प्रत्यय (Return)
    KeywordMan,     // मान (Var)
    
    KeywordArambh,  // आरम्भ (Begin Block)
    KeywordSamapt,  // समाप्त (End Block)
    KeywordVicharaya, // विचारय (Match)
    KeywordPrakar,   // प्रकार (Enum)
    KeywordKhanda,   // खंड (Array)
    KeywordPath,     // पठ (Read)
    KeywordImport,   // आयात (Import)
    KeywordSaha,     // सह (Concurrency/Together)
    Underscore,       // _ (Default pattern)
    
    // Vibhakti Suffixes
    Vibhakti(VibhaktiCase),
    
    // Types
    TypeAnk,
    TypeAnank,
    TypeDashansh,
    TypeBool,
    TypeAkshar,
    TypeSutra,
    TypeShunya,
    
    // Symbols
    LBrace,      // {
    RBrace,      // }
    LParen,      // (
    RParen,      // )
    LBracket,    // [
    RBracket,    // ]
    Equals,      // =
    DoubleEquals, // ==
    NotEquals,    // !=
    LessThanEquals, // <=
    GreaterThanEquals, // >=
    Plus,        // +
    Minus,       // -
    Multiply,    // *
    Divide,      // /
    Modulo,      // %
    GreaterThan, // >
    LessThan,    // <
    Purnaviram,  // ।
    Dot,         // .
    Colon,       // :
    Semicolon,   // ;
    Comma,       // ,
    Arrow,       // ->
    Ampersand,   // &

    // Literals
    Identifier(String),
    Number(String),
    StringLit(String),

    EndOfFile,
    Unknown(char),
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenType,
    pub line: usize,
    pub column: usize,
    pub lexeme: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct Lexer<'a> {
    input: &'a str,
    chars: Peekable<Chars<'a>>,
    line: usize,
    column: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.chars().peekable(),
            line: 1,
            column: 1,
        }
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.chars.next();
        if let Some(ch) = c {
            if ch == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += 1;
            }
        }
        c
    }

    fn peek(&mut self) -> Option<&char> {
        self.chars.peek()
    }

    fn skip_whitespace(&mut self) {
        while let Some(&c) = self.peek() {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn skip_comment(&mut self) {
        while let Some(&c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.advance();
        }
    }

    fn read_identifier(&mut self, first: char) -> String {
        let mut ident = String::new();
        ident.push(first);
        
        while let Some(&c) = self.peek() {
            // Include Devanagari range \u{0900} to \u{097F}
            if c.is_alphanumeric() || c == '_' || ('\u{0900}' <= c && c <= '\u{097F}' && c != '।') {
                ident.push(self.advance().unwrap());
            } else {
                break;
            }
        }
        ident
    }

    fn read_number(&mut self, first: char) -> String {
        let mut num = String::new();
        num.push(first);
        
        while let Some(&c) = self.peek() {
            if c.is_ascii_digit() || ('\u{0966}' <= c && c <= '\u{096F}') || c == '.' {
                num.push(self.advance().unwrap());
            } else {
                break;
            }
        }
        num
    }

    fn read_string(&mut self) -> Option<String> {
        // First quote already consumed
        let mut s = String::new();
        while let Some(&c) = self.peek() {
            if c == '"' {
                self.advance();
                return Some(s);
            }
            if c == '\\' {
                self.advance();
                if let Some(next) = self.advance() {
                    match next {
                        'n' => s.push('\n'),
                        'r' => s.push('\r'),
                        't' => s.push('\t'),
                        '\\' => s.push('\\'),
                        '"' => s.push('"'),
                        _ => {
                            s.push('\\');
                            s.push(next);
                        }
                    }
                }
            } else {
                s.push(self.advance().unwrap());
            }
        }
        None // Unterminated string
    }

    pub fn next_token(&mut self) -> Token {
        self.skip_whitespace();

        let start_line = self.line;
        let start_col = self.column;

        let char = match self.advance() {
            Some(c) => c,
            None => {
                return Token {
                    kind: TokenType::EndOfFile,
                    line: self.line,
                    column: self.column,
                    lexeme: String::new(),
                }
            }
        };

        if char == '/' {
            if let Some(&'/') = self.peek() {
                self.skip_comment();
                return self.next_token();
            }
        }

        let kind = match char {
            '{' => TokenType::LBrace,
            '}' => TokenType::RBrace,
            '(' => TokenType::LParen,
            ')' => TokenType::RParen,
            '[' => TokenType::LBracket,
            ']' => TokenType::RBracket,
            '+' => TokenType::Plus,
            '-' => {
                if let Some(&'>') = self.peek() {
                    self.advance();
                    TokenType::Arrow
                } else {
                    TokenType::Minus
                }
            },
            '*' => TokenType::Multiply,
            '/' => TokenType::Divide,
            '%' => TokenType::Modulo,
            '=' => {
                if let Some(&'=') = self.peek() {
                    self.advance();
                    TokenType::DoubleEquals
                } else {
                    TokenType::Equals
                }
            },
            '>' => {
                if let Some(&'=') = self.peek() {
                    self.advance();
                    TokenType::GreaterThanEquals
                } else {
                    TokenType::GreaterThan
                }
            },
            '<' => {
                if let Some(&'=') = self.peek() {
                    self.advance();
                    TokenType::LessThanEquals
                } else {
                    TokenType::LessThan
                }
            },
            '!' => {
                if let Some(&'=') = self.peek() {
                    self.advance();
                    TokenType::NotEquals
                } else {
                    TokenType::Unknown('!')
                }
            },
            '.' => TokenType::Dot,
            ':' => TokenType::Colon,
            ',' => TokenType::Comma,
            // Devanagari Danda (Purnaviram) or Pipe
            '|' | '।' => TokenType::Purnaviram,
            '&' => TokenType::Ampersand,
            ';' => TokenType::Semicolon,
            '"' => {
                if let Some(s) = self.read_string() {
                    TokenType::StringLit(s)
                } else {
                    TokenType::Unknown('"')
                }
            },
            c if c.is_ascii_digit() || ('\u{0966}' <= c && c <= '\u{096F}') => {
                TokenType::Number(self.read_number(c))
            },
            c if c.is_alphabetic() || c == '_' || ('\u{0900}' <= c && c <= '\u{097F}') => {
                let text = self.read_identifier(c);
                match text.as_str() {
                    "अस्तु" => TokenType::KeywordAstu,
                    "भवतु" => TokenType::KeywordBhavatu,
                    "कर्म" => TokenType::KeywordKarma,
                    "संरचना" => TokenType::KeywordSanrachana,
                    "फलम्" => TokenType::KeywordPhalam,
                    
                    "यदि" => TokenType::KeywordYadi,
                    "तर्हि" => TokenType::KeywordTarhi,
                    "अन्यथा" => TokenType::KeywordAnyatha,
                    
                    "यावत्" => TokenType::KeywordYavat,
                    "पर्यन्तम्" => TokenType::KeywordParyantam,
                    "विराम" => TokenType::KeywordViram,
                    "अनुवर्त" => TokenType::KeywordAnuvart,
                    "सह" => TokenType::KeywordSaha,
                    
                    // Panini++
                    "सूत्र" => TokenType::KeywordSutra,
                    "इति" => TokenType::KeywordIti,
                    "वद" => TokenType::KeywordVada,
                    "वदति" => TokenType::KeywordVada,
                    "वदत्" => TokenType::KeywordVada,
                    "प्रत्यय" => TokenType::KeywordPratyaya,
                    "मान" => TokenType::KeywordMan,
                    
                    "आरम्भ" => TokenType::KeywordArambh,
                    "समाप्त" => TokenType::KeywordSamapt,
                    "विचारय" => TokenType::KeywordVicharaya,
                    "प्रकार" => TokenType::KeywordPrakar,
                    "खंड" => TokenType::KeywordKhanda,
                    "पठ" => TokenType::KeywordPath,
                    "Path" => TokenType::KeywordPath,
                    "आयात" => TokenType::KeywordImport,
                    "_" => TokenType::Underscore,

                    // English Aliases for Panini++
                    "sutra" => TokenType::KeywordSutra,
                    "iti" => TokenType::KeywordIti,
                    "vada" => TokenType::KeywordVada,
                    "vadati" => TokenType::KeywordVada,
                    "vadat" => TokenType::KeywordVada,
                    "pratyaya" => TokenType::KeywordPratyaya,
                    "man" => TokenType::KeywordMan,
                    "yadi" => TokenType::KeywordYadi,
                    "tarhi" => TokenType::KeywordTarhi,
                    "anyatha" => TokenType::KeywordAnyatha,
                     "yavat" | "yaavat" => TokenType::KeywordYavat,
                    "viram" => TokenType::KeywordViram,
                    "avyuha" => TokenType::KeywordKhanda,
                    "khanda" => TokenType::KeywordKhanda,
                    "Khanda" => TokenType::KeywordKhanda,
                    "path" => TokenType::KeywordPath,
                    "prakar" => TokenType::KeywordPrakar,
                    "sanrachana" => TokenType::KeywordSanrachana,
                    "sandhi" => TokenType::KeywordSanrachana,
                    "struct" => TokenType::KeywordSanrachana,
                    "pratyagam" | "pratyaya" => TokenType::KeywordPratyaya,
                    
                    "import" => TokenType::KeywordImport,
                    
                    // English Control Flow
                    "while" => TokenType::KeywordYavat,
                    "if" => TokenType::KeywordYadi,
                    "else" => TokenType::KeywordAnyatha,
                    "break" => TokenType::KeywordViram,
                    "continue" => TokenType::KeywordAnuvart,
                    "return" => TokenType::KeywordPratyaya,
                    "match" => TokenType::KeywordVicharaya,
                    "saha" => TokenType::KeywordSaha,
                    "paryantam" => TokenType::KeywordParyantam,
                    "dosha" => TokenType::KeywordDosha,

                    // Types
                    "अंक" => TokenType::TypeAnk,
                    "अनंक" => TokenType::TypeAnank,
                    "दशांश" => TokenType::TypeDashansh,
                    "बूल" => TokenType::TypeBool,
                    "अक्षर" => TokenType::TypeAkshar,
                    // "सूत्र" => TokenType::TypeSutra, // Now KeywordSutra
                    "वाक्य" => TokenType::TypeSutra, // New String Type Name? No, TypeSutra is enum variant. 
                                                     // Lexer returns TypeSutra variant for "vakya"?
                    "शून्य" => TokenType::TypeShunya,
                    
                    // English Types
                    "int" | "Ank" => TokenType::TypeAnk,
                    "float" | "Float" => TokenType::TypeDashansh,
                    "dashansh" | "Dashansh" => TokenType::TypeDashansh,
                    "string" | "String" => TokenType::TypeSutra,
                    "bool" | "Bool" => TokenType::TypeBool,
                    "void" | "Void" => TokenType::TypeShunya,
                    "purnank" | "Purnank" => TokenType::TypeAnk,

                    // Vibhakti Suffixes (Devanagari & English)
                    "म्" => TokenType::Vibhakti(VibhaktiCase::Accusative),
                    "ena" | "en" | "एन" | "ण" => TokenType::Vibhakti(VibhaktiCase::Instrumental),
                    "aya" | "आय" => TokenType::Vibhakti(VibhaktiCase::Dative),
                    "tah" | "at" | "तः" | "आत्" => TokenType::Vibhakti(VibhaktiCase::Ablative),
                    "asya" | "स्य" => TokenType::Vibhakti(VibhaktiCase::Genitive),
                    "su" | "सु" => TokenType::Vibhakti(VibhaktiCase::Locative),

                    _ => TokenType::Identifier(text.clone()),
                }
            },
            c => TokenType::Unknown(c),
        };

        // For literals like Number/Identifier, we might want the exact lexeme,
        // but since we reconstructed it, it's fine. Ideally we slice the input.
        // For now, simple construction.
        Token {
            kind,
            line: start_line,
            column: start_col,
            lexeme: String::from(""), // Placeholder if not needed immediately
        }
    }
}
