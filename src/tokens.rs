use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Clone, PartialEq)] 
pub struct Token {
    pub token_type: TokenType,
    pub position: Position,
}

// operators
#[derive(Debug, Clone, PartialEq)]
pub enum Op { 
    Add, Subtract, Multiply, Divide, Modulo,
    And, Or, Not, // hehe
}
impl TokenMapping for Op {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["+", "pluss"], Op::Add),
            (vec!["-", "minus"], Op::Subtract),
            (vec!["*", "ganger"], Op::Multiply),
            (vec!["/", "delt"], Op::Divide),
            (vec!["%", "mod", "modulus"], Op::Modulo),
            (vec!["&&", "og"], Op::And),
            (vec!["||", "eller"], Op::Or),
            (vec!["!", "ikke"], Op::Not),
        ]
    }
}

// comparison operators
#[derive(Debug, Clone, PartialEq)]
pub enum Comp {
    Equals, Larger, Less, LessOrEq, LargerOrEq, NotEquals,
}
impl TokenMapping for Comp {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["==", "lik"], Comp::Equals),
            (vec!["!=", "=!"], Comp::NotEquals),
            (vec![">", "større", "over"], Comp::Larger),
            (vec!["<", "mindre", "under"], Comp::Less),
            (vec!["<=", "=<"], Comp::LessOrEq),
            (vec![">=", "=>"], Comp::LargerOrEq),
        ]
    }
}

// comparison words
#[derive(Debug, Clone, PartialEq)]
pub enum CompWord {
    Is, Than,
}
impl TokenMapping for CompWord {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["er"], CompWord::Is),
            (vec!["enn"], CompWord::Than),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kw { // keywords
    Set, If, Else, While, For, In, // Each,
    Function, Return, Fail,
    Break, Continue,
    Use, As, // importing
    Catch,
}
impl TokenMapping for Kw {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["sett"], Kw::Set),
            (vec!["hvis"], Kw::If),
            (vec!["ellers"], Kw::Else),
            (vec!["mens"], Kw::While),
            (vec!["for"], Kw::For),
            (vec!["i"], Kw::In),
            // (vec!["hver"], Kw::Each),
            (vec!["fn", "funksjon"], Kw::Function),
            (vec!["returner"], Kw::Return),
            (vec!["bryt"], Kw::Break),
            (vec!["fortsett"], Kw::Continue),
            (vec!["bruk"], Kw::Use),
            (vec!["som"], Kw::As),
            (vec!["feil"], Kw::Fail),
            (vec!["fang"], Kw::Catch),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Var(String),
    Number(i32),
    String(String),
    Bool(Bool),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Bool {
    True, False,
}
impl TokenMapping for Bool {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["true", "sant", "sann"], Bool::True),
            (vec!["false", "falsk", "usann"], Bool::False),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Assign {
    To, // regular ahh assign
    PlusOne,
    MinusOne,
    AddEq,
    MinusEq,
}
impl TokenMapping for Assign {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["=", "til"], Assign::To),
            (vec!["++"], Assign::PlusOne),
            (vec!["--"], Assign::MinusOne),
            (vec!["+=", "=+"], Assign::AddEq),
            (vec!["-=", "=-"], Assign::MinusEq),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Delim {
    LeftParen, RightParen,
    LeftCurly,RightCurly,
    LeftSquare, RightSquare,
    Dot, Comma, Semicolon, Colon,
    Arrow, Question,
}
impl TokenMapping for Delim {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> {
        vec![
            (vec!["("], Delim::LeftParen),
            (vec![")"], Delim::RightParen),
            (vec!["{"], Delim::LeftCurly),
            (vec!["}"], Delim::RightCurly),
            (vec!["["], Delim::LeftSquare),
            (vec!["]"], Delim::RightSquare),
            (vec![","], Delim::Comma),
            (vec![";"], Delim::Semicolon),
            (vec!["."], Delim::Dot),
            (vec![":"], Delim::Colon),
            (vec!["->", "gir"], Delim::Arrow),
            (vec!["?"], Delim::Question),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenType {
    Kw(Kw),
    Op(Op),
    Comp(Comp),
    Literal(Literal),
    Delim(Delim),
    Assign(Assign),
    CompWord(CompWord),
    Eof,
}
impl TokenType {
    pub fn display(&self) -> String {
        match self {
            TokenType::Op(op) => op.display().to_string(),
            TokenType::Comp(comp) => comp.display().to_string(),
            TokenType::CompWord(word) => word.display().to_string(),
            TokenType::Kw(kw) => kw.display().to_string(),
            TokenType::Assign(assign) => assign.display().to_string(),
            TokenType::Delim(delim) => delim.display().to_string(),
            TokenType::Literal(Literal::Var(name)) => name.clone(),
            TokenType::Literal(Literal::Number(n)) => n.to_string(),
            TokenType::Literal(Literal::String(s)) => format!("\"{}\"", s),
            TokenType::Literal(Literal::Bool(bool)) => match bool {
                Bool::True => "true".to_string(),
                Bool::False => "false".to_string(),
            },
            TokenType::Eof => "EOF".to_string(),
        }
    }
}

pub fn token_map() -> HashMap<&'static str, TokenType> {
    let mut map = HashMap::new();

    map.extend(Op::aliases());
    map.extend(Comp::aliases());
    map.extend(CompWord::aliases());
    map.extend(Kw::aliases());
    map.extend(Assign::aliases());
    map.extend(Delim::aliases());
    map.extend(Bool::aliases());

    return map
}

// maps tokens to their types and a representation for display
pub trait TokenMapping {
    fn mappings() -> Vec<(Vec<&'static str>, Self)> where Self: Sized;
    
    fn display(&self) -> &'static str where Self: PartialEq + Sized {
        Self::mappings()
            .iter()
            .find(|(_, variant)| variant == self)
            .map(|(aliases, _)| aliases[0])
            .unwrap()
    }
    
    fn aliases() -> Vec<(&'static str, TokenType)> where Self: Sized + Into<TokenType> + Clone {
        Self::mappings()
            .into_iter()
            .flat_map(|(aliases, variant)| {
                aliases.into_iter().map(move |alias| (alias, variant.clone().into()))
            })
            .collect()
    }
}

impl Into<TokenType> for Op {
    fn into(self) -> TokenType {
        TokenType::Op(self)
    }
}

impl Into<TokenType> for Comp {
    fn into(self) -> TokenType {
        TokenType::Comp(self)
    }
}

impl Into<TokenType> for CompWord {
    fn into(self) -> TokenType {
        TokenType::CompWord(self)
    }
}

impl Into<TokenType> for Kw {
    fn into(self) -> TokenType {
        TokenType::Kw(self)
    }
}

impl Into<TokenType> for Literal {
    fn into(self) -> TokenType {
        TokenType::Literal(self)
    }
}

impl Into<TokenType> for Bool {
    fn into(self) -> TokenType {
        TokenType::Literal(Literal::Bool(self))
    }
}

impl Into<TokenType> for Assign {
    fn into(self) -> TokenType {
        TokenType::Assign(self)
    }
}

impl Into<TokenType> for Delim {
    fn into(self) -> TokenType {
        TokenType::Delim(self)
    }
}