use crate::error::*;
use crate::tokens::*;
use std::collections::VecDeque;

// this performs BOTH natural language for comparisons -> neat (x > y) && !(x == y)
// and it does automatic semicolon insertion! a semicolon will never be inside a comparison sequence.

pub fn preprocess(tokens: Vec<Token>, diag: &mut DiagList) -> Vec<Token> {
    let mut preprocessor = Preprocessor::new(tokens);
    preprocessor.process(diag)
}

fn check_semicolon(prev_token: &Token, current_token: &Token) -> bool {
    // only on line break
    if current_token.position.line <= prev_token.position.line {
        return false;
    }

    // if last token can end a statement
    match &prev_token.token_type {
        TokenType::Literal(_) => {}
        TokenType::Kw(Kw::Break) | TokenType::Kw(Kw::Continue) => {}
        TokenType::Delim(Delim::RightParen | Delim::RightSquare | Delim::RightCurly) => {}
        TokenType::Assign(Assign::PlusOne | Assign::MinusOne) => {}
        TokenType::Kw(Kw::Return) => {}
        _ => return false,
    };

    // if the new token indicates new statement
    if matches!(
        current_token.token_type,
        TokenType::Op(_)
            | TokenType::Comp(_)
            | TokenType::Delim(Delim::LeftParen | Delim::LeftSquare | Delim::Comma | Delim::Dot)
            | TokenType::Assign(Assign::To | Assign::AddEq | Assign::MinusEq)
            | TokenType::Kw(Kw::Else)
    ) {
        return false;
    }

    true
}

#[derive(Debug, Clone)]
struct Comparison {
    subject: Token,
    comparator: Token,
    object: Token,
    negated: bool,
}

pub struct Preprocessor {
    tokens: VecDeque<Token>,
    output: Vec<Token>,
    last_token: Option<Token>, // asi
}

impl Preprocessor {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens: tokens.into(),
            output: Vec::new(),
            last_token: None,
        }
    }

    // words that can be used in comparisons
    fn is_comparative(&self, token: &Token) -> bool {
        matches!(
            &token.token_type,
            TokenType::Op(Op::And)
                | TokenType::Op(Op::Or)
                | TokenType::Op(Op::Not)
                | TokenType::Literal(_)
                | TokenType::Comp(_)
                | TokenType::CompWord(_)
        )
    }

    fn consume(&mut self) -> Option<Token> {
        self.tokens.pop_front()
    }

    fn process(&mut self, diag: &mut DiagList) -> Vec<Token> {
        while let Some(_front) = self.tokens.front() {
            if self.is_comparison_chain() {
                self.comparison_chain(diag);
            } else {
                let token = self.consume().unwrap();

                // asi
                if let Some(ref last_token) = self.last_token {
                    if check_semicolon(last_token, &token) {
                        self.output.push(Token {
                            token_type: TokenType::Delim(Delim::Semicolon),
                            position: Position {
                                line: token.position.line,
                                column: 1,
                            },
                        });
                    }
                }

                self.last_token = Some(token.clone());

                self.output.push(token);
            }
        }
        self.output.clone()
    }

    fn comparison_chain(&mut self, diag: &mut DiagList) {
        let mut groups = Vec::new();
        let mut current_group: Vec<Token> = Vec::new();
        let mut last_subject: Option<Token> = None;

        while let Some(front) = self.tokens.front() {
            if !self.is_comparative(front) {
                break;
            }

            // if it starts with a connector followed by parentheses, break the chain
            if matches!(
                front.token_type,
                TokenType::Op(Op::And) | TokenType::Op(Op::Or)
            ) {
                if let Some(next_token) = self.tokens.get(1) {
                    if next_token.token_type == TokenType::Delim(Delim::LeftParen) {
                        break;
                    }
                }
            }

            let token = self.consume().unwrap();

            // make new groups at literals followed by and/or
            if matches!(
                token.token_type,
                TokenType::Op(Op::And) | TokenType::Op(Op::Or)
            ) {
                if let Some(last) = current_group.last() {
                    if matches!(last.token_type, TokenType::Literal(_)) {
                        groups.push(current_group);
                        current_group = vec![token];
                        continue;
                    }
                }
            }

            current_group.push(token);
        }

        if !current_group.is_empty() {
            groups.push(current_group);
        }

        let mut first_group = true;
        for group_data in groups {
            self.group(group_data, &mut last_subject, first_group, diag);
            first_group = false;
        }
    }

    fn group(
        &mut self,
        mut group: Vec<Token>,
        last_subject: &mut Option<Token>,
        is_first_group: bool,
        diag: &mut DiagList,
    ) {
        let first = group[0].clone();
        let group_pos = first.position.clone();

        // take out the and/or
        let mut connector = None;
        if !is_first_group
            && matches!(
                first.token_type,
                TokenType::Op(Op::And) | TokenType::Op(Op::Or)
            )
        {
            connector = Some(group.remove(0))
        };

        // count and remove initial NOTs
        let not_count = group
            .iter()
            .take_while(|t| t.token_type == TokenType::Op(Op::Not))
            .count();
        group.drain(..not_count);

        // get subject, either the first literal or the last subject
        let subject = if matches!(group[0].token_type, TokenType::Literal(_)) {
            let subject = group[0].clone();
            *last_subject = Some(subject.clone()); // update last subject
            subject
        } else if let Some(subject) = last_subject {
            subject.clone()
        } else {
            diag.error(
                "No subject for comparison found in group",
                Some(group_pos.clone()),
            );
            return;
        };

        // check if there is an is and/or comparison word
        let (has_is, has_comp) =
            group.iter().fold((false, false), |(is, comp), token| {
                match &token.token_type {
                    TokenType::CompWord(CompWord::Is) => (true, comp),
                    TokenType::Comp(_) => (is, true),
                    _ => (is, comp),
                }
            });

        // remove "than" and "is" if it's alone
        group.retain(|token| {
            token.token_type != TokenType::CompWord(CompWord::Than)
                && !(has_is && has_comp && token.token_type == TokenType::CompWord(CompWord::Is))
        });

        // convert all remaining "is" to equals
        group
            .iter_mut()
            .filter(|token| token.token_type == TokenType::CompWord(CompWord::Is))
            .for_each(|token| token.token_type = TokenType::Comp(Comp::Equals));

        // turn the comparisons in the group into individual comparisons
        let comparisons = self.group_comparisons(group, &subject, diag);

        // add group to output
        if !comparisons.is_empty() {
            self.add_group(connector, not_count, comparisons, diag);
        }
    }

    fn group_comparisons(
        &self,
        group: Vec<Token>,
        subject: &Token,
        diag: &mut DiagList,
    ) -> Vec<Comparison> {
        let tokens = if group.first().is_some_and(|token| {
            matches!(token.token_type, TokenType::Literal(_))
                && token.token_type == subject.token_type
        }) {
            &group[1..]
        } else {
            &group[..]
        };

        tokens
            .split(|t| matches!(t.token_type, TokenType::Op(Op::Or) | TokenType::Op(Op::And)))
            .filter_map(|comp_tokens| {
                if comp_tokens.is_empty() {
                    diag.warn(
                        "Empty comparison found, skipping",
                        Some(subject.position.clone()),
                    );
                    return None;
                }

                let (not_count, comparator, object) = comp_tokens.iter().fold(
                    (0, None, None),
                    |(mut not_count, mut comp, mut obj), token| {
                        match &token.token_type {
                            TokenType::Op(Op::Not) => not_count += 1,
                            TokenType::Comp(_) if comp.is_none() => comp = Some(token.clone()),
                            TokenType::Literal(_) if obj.is_none() => obj = Some(token.clone()),
                            _ => {}
                        }
                        (not_count, comp, obj)
                    },
                );

                let comparator = match comparator {
                    Some(comp) => comp,
                    None => {
                        diag.warn(
                            "Comparison missing operator, skipping",
                            Some(subject.position.clone()),
                        );
                        return None;
                    }
                };

                // get last literal if no object was found
                let object = object.or_else(|| {
                    group
                        .iter()
                        .rev()
                        .find(|t| matches!(t.token_type, TokenType::Literal(_)))
                        .cloned()
                });

                let object = match object {
                    Some(object) => object,
                    None => {
                        diag.warn(
                            "Comparison missing object to compare with, skipping",
                            Some(subject.position.clone()),
                        );
                        return None;
                    }
                };

                Some(Comparison {
                    subject: subject.clone(),
                    comparator,
                    object,
                    negated: not_count % 2 != 0,
                })
            })
            .collect()
    }

    fn add_group(
        &mut self,
        connector: Option<Token>,
        not_count: usize,
        comparisons: Vec<Comparison>,
        _: &mut DiagList,
    ) {
        // connector (and/or)
        if let Some(connector) = connector {
            self.output.push(connector);
        }

        let needs_group_parens = (not_count % 2 != 0) || comparisons.len() > 1;
        let group_pos = comparisons.first().unwrap().subject.position.clone();

        // Add group negation
        if not_count % 2 != 0 {
            self.output.push(Token {
                token_type: TokenType::Op(Op::Not),
                position: group_pos.clone(),
            });
        }

        // opening (
        if needs_group_parens {
            self.output.push(Token {
                token_type: TokenType::Delim(Delim::LeftParen),
                position: group_pos.clone(),
            });
        }

        // Emit comparisons
        for (i, mut comparison) in comparisons.into_iter().enumerate() {
            if i > 0 {
                self.output.push(Token {
                    token_type: TokenType::Op(Op::Or),
                    position: comparison.subject.position.clone(),
                });
            }

            // Handle != by converting to NOT (x == y)
            let mut final_negated = comparison.negated;
            if let TokenType::Comp(Comp::NotEquals) = comparison.comparator.token_type {
                comparison.comparator.token_type = TokenType::Comp(Comp::Equals);
                final_negated = !final_negated;
            }

            if final_negated {
                self.output.push(Token {
                    token_type: TokenType::Op(Op::Not),
                    position: comparison.subject.position.clone(),
                });
            }

            self.output.push(Token {
                token_type: TokenType::Delim(Delim::LeftParen),
                position: comparison.subject.position.clone(),
            });

            let subj_pos = comparison.subject.position.clone();

            self.output.push(comparison.subject);
            self.output.push(comparison.comparator);
            self.output.push(comparison.object);
            self.output.push(Token {
                token_type: TokenType::Delim(Delim::RightParen),
                position: subj_pos,
            });
        }

        // closing )
        if needs_group_parens {
            self.output.push(Token {
                token_type: TokenType::Delim(Delim::RightParen),
                position: group_pos,
            });
        }

        if let Some(last_added) = self.output.last() {
            self.last_token = Some(last_added.clone());
        }
    }

    fn is_comparison_chain(&self) -> bool {
        let mut has_comp = false;
        let mut has_literal = false;

        for token in &self.tokens {
            if !self.is_comparative(token) {
                break;
            }

            match &token.token_type {
                TokenType::Comp(_) | TokenType::CompWord(CompWord::Is) => has_comp = true,
                TokenType::Literal(_) => has_literal = true,
                _ => {}
            }

            if has_comp && has_literal {
                return true;
            }
        }

        false
    }
}
