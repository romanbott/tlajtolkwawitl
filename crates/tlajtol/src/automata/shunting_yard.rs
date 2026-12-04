use std::collections::{BTreeSet, VecDeque};
use std::iter::Peekable;
use std::ops::RangeInclusive;
use std::str::Chars;

/// Represents a token in a regular expression.
///
/// This enum includes literal characters and all supported operators.
#[derive(Debug, PartialEq, Clone)]
pub enum RegexToken {
    /// The Kleene star operator (`*`), for zero or more repetitions.
    Kleene,
    /// The positive closure operator (`+`), for one or more repetitions.
    PositiveClosure,
    /// The optionality operator (`?`), for zero or one repetition.
    Optional,
    /// The concatenation operator (implicitly added), for joining expressions.
    Concat,
    /// The union operator (`|`).
    Union,
    /// An opening parenthesis (`(`).
    OpenParen,
    /// A closing parenthesis (`)`).
    CloseParen,
    /// A literal character.
    Character(char),
    /// List of literal characters.
    CharClass(Vec<char>),
}

impl RegexToken {
    /// Checks if the token is an operator.
    fn is_operator(&self) -> bool {
        !matches!(self, RegexToken::Character(_) | RegexToken::CharClass(_))
    }

    /// Returns the precedence of an operator. Higher numbers mean higher precedence.
    /// This is crucial for the Shunting-yard algorithm.
    fn precedence(&self) -> u8 {
        match self {
            RegexToken::Kleene => 8,
            RegexToken::PositiveClosure => 8,
            RegexToken::Optional => 8,
            RegexToken::Concat => 7,
            RegexToken::Union => 6,
            RegexToken::OpenParen => 5,
            RegexToken::CloseParen => 5,
            RegexToken::Character(_) => 0,
            RegexToken::CharClass(_) => 0,
        }
    }
}

/// Converts a character into its corresponding `RegexToken` representation.
impl From<&char> for RegexToken {
    fn from(value: &char) -> Self {
        match value {
            '*' => RegexToken::Kleene,
            '+' => RegexToken::PositiveClosure,
            '?' => RegexToken::Optional,
            '|' => RegexToken::Union,
            '(' => RegexToken::OpenParen,
            ')' => RegexToken::CloseParen,
            c => RegexToken::Character(*c),
        }
    }
}

const OPERATORS: [char; 6] = ['*', '+', '?', '|', '(', ')'];
const UNARY_OPERATORS: [char; 3] = ['*', '+', '?'];
const WHITE_SPACE_ESC: [char; 3] = ['t', 'r', 'n'];

/// Checks if a character is a regex operator.
fn is_operator(input: &char) -> bool {
    OPERATORS.contains(input)
}

/// Checks if a character is a unary operator (applies to a single preceding operand).
fn is_unary(input: &char) -> bool {
    UNARY_OPERATORS.contains(input)
}

/// Checks if a character is a escape code for whitespace
fn is_white_space_esc(input: &char) -> bool {
    WHITE_SPACE_ESC.contains(input)
}

/// Checks if a character is escapable, like (, ), *, +, ?, |
fn is_escapable(input: &char) -> bool {
    is_operator(input) || is_unary(input) || is_white_space_esc(input)
}

/// Inserts explicit concatenation operators into the regular expression.
///
/// This is a preprocessing step for the Shunting-yard algorithm, which
/// expects all operators to be explicitly present.
fn explicit_concat(input: &str) -> Vec<RegexToken> {
    let mut chars = input.chars().peekable();
    let mut output: Vec<RegexToken> = Vec::new();
    let mut previous_can_end = false;

    while let Some(c) = chars.next() {
        let token = if c == '[' {
            RegexToken::CharClass(parse_char_class(&mut chars))
        } else if c == '\\' {
            parse_escape(&mut chars)
        } else {
            RegexToken::from(&c)
        };

        let current_can_start = matches!(
            &token,
            RegexToken::Character(_) | RegexToken::CharClass(_) | RegexToken::OpenParen
        );

        if previous_can_end && current_can_start {
            output.push(RegexToken::Concat);
        }

        previous_can_end = matches!(
            &token,
            RegexToken::Character(_)
                | RegexToken::CharClass(_)
                | RegexToken::CloseParen
                | RegexToken::Kleene
                | RegexToken::PositiveClosure
                | RegexToken::Optional
        );

        output.push(token);
    }

    output
}

fn parse_escape(chars: &mut Peekable<Chars<'_>>) -> RegexToken {
    match chars.next().expect("trailing backlash in regex") {
        'n' => RegexToken::Character('\n'),
        't' => RegexToken::Character('\t'),
        'r' => RegexToken::Character('\r'),
        other => RegexToken::Character(other),
    }
}

/// Implements the Shunting-yard algorithm to convert infix to postfix (RPN).
#[derive(Debug)]
struct ShuntingYard {
    /// The queue of `RegexToken`s to be processed.
    input: VecDeque<RegexToken>,
    /// The queue to store the resulting RPN expression.
    output: VecDeque<RegexToken>,
    /// The stack used to temporarily hold operators.
    operator_stack: Vec<RegexToken>,
}

impl ShuntingYard {
    /// Initializes a new `ShuntingYard` instance from a regular expression string.
    fn new(input: &str) -> ShuntingYard {
        ShuntingYard {
            input: explicit_concat(input).into(),
            output: VecDeque::new(),
            operator_stack: vec![],
        }
    }

    /// Processes the next token from the input queue.
    fn consume_next(&mut self) {
        let current = self.input.pop_front().unwrap();

        if current.is_operator() {
            self.process_operator(current)
        } else {
            self.output.push_back(current);
        }
    }

    /// Handles the logic for processing an operator, based on its precedence
    /// and the state of the operator stack.
    fn process_operator(&mut self, current: RegexToken) {
        match current {
            RegexToken::OpenParen => self.operator_stack.push(RegexToken::OpenParen),
            RegexToken::CloseParen => {
                while let Some(a) = self.operator_stack.pop() {
                    if matches!(a, RegexToken::OpenParen) {
                        break;
                    } else {
                        self.output.push_back(a);
                    }
                }
            }
            RegexToken::Character(_) | RegexToken::CharClass(_) => {
                unreachable!("There should not be Character's in the operator stack")
            }
            other => {
                while let Some(a) = self.operator_stack.pop() {
                    if matches!(a, RegexToken::OpenParen) {
                        self.operator_stack.push(a);
                        self.operator_stack.push(other.clone());
                        break;
                    } else if a.precedence() >= other.precedence() {
                        self.output.push_back(a);
                    } else {
                        self.operator_stack.push(a);
                        self.operator_stack.push(other.clone());
                        break;
                    }
                }
                if self.operator_stack.is_empty() {
                    self.operator_stack.push(other);
                }
            }
        }
    }

    /// Converts the input regular expression into RPN.
    fn to_rpn(&mut self) {
        while !self.input.is_empty() {
            self.consume_next();
        }
        while let Some(operator) = self.operator_stack.pop() {
            self.output.push_back(operator);
        }
    }
}

const PRINTABLE_ASCII: RangeInclusive<char> = ' '..='~';

fn parse_char_class(chars: &mut Peekable<Chars>) -> Vec<char> {
    let negated = if let Some(&'^') = chars.peek() {
        chars.next();
        true
    } else {
        false
    };

    let mut set = BTreeSet::new();

    loop {
        let c = chars.next().expect("unterminated character class");

        if c == ']' {
            break;
        }

        let start = if c == '\\' {
            parse_char_class_escape(chars)
        } else {
            c
        };

        if Some(&'-') == chars.peek() {
            let mut lookahead = chars.clone();
            lookahead.next();

            if let Some(&end_marker) = lookahead.peek()
                && end_marker != ']'
            {
                chars.next();

                let end = parse_class_char(chars);

                assert!(start <= end, "invalid character range {start:?}-{end:?}");

                for ch in start..=end {
                    set.insert(ch);
                }
                continue;
            }
        }

        set.insert(start);
    }

    if negated {
        (PRINTABLE_ASCII).filter(|c| !set.contains(c)).collect()
    } else {
        set.into_iter().collect()
    }
}

fn parse_class_char(chars: &mut Peekable<Chars<'_>>) -> char {
    match chars.next().expect("unterminated character class") {
        '\\' => parse_char_class_escape(chars),
        c => c,
    }
}

fn parse_char_class_escape(chars: &mut Peekable<Chars<'_>>) -> char {
    match chars.next().expect("trailing backslash in character class") {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        c => c,
    }
}

/// Public function to convert a regular expression string to a deque of `RegexToken`s in RPN.
pub fn regex_to_atoms(regex: &str) -> VecDeque<RegexToken> {
    let mut st = ShuntingYard::new(regex);
    st.to_rpn();
    st.output
}

/// Unit tests for the Shunting-yard algorithm implementation.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_or() {
        let input = "a|b";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Union,
            RegexToken::Character('b'),
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }
    #[test]
    fn test_basic_concat() {
        let input = "ab";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Concat,
            RegexToken::Character('b'),
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_basic_concat_after_unary() {
        let input = "ab*c";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Concat,
            RegexToken::Character('b'),
            RegexToken::Kleene,
            RegexToken::Concat,
            RegexToken::Character('c'),
        ];

        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parens() {
        let input = "(a)(b)";
        let expected = vec![
            RegexToken::OpenParen,
            RegexToken::Character('a'),
            RegexToken::CloseParen,
            RegexToken::Concat,
            RegexToken::OpenParen,
            RegexToken::Character('b'),
            RegexToken::CloseParen,
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_parens_after_unary() {
        let input = "a*(b)";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Concat,
            RegexToken::OpenParen,
            RegexToken::Character('b'),
            RegexToken::CloseParen,
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_char_after_kleen() {
        let input = "a*b";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Concat,
            RegexToken::Character('b'),
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_escape() {
        let input = r"a\)b\*c\+\n";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Concat,
            RegexToken::Character(')'),
            RegexToken::Concat,
            RegexToken::Character('b'),
            RegexToken::Concat,
            RegexToken::Character('*'),
            RegexToken::Concat,
            RegexToken::Character('c'),
            RegexToken::Concat,
            RegexToken::Character('+'),
            RegexToken::Concat,
            RegexToken::Character('\n'),
        ];
        let result = explicit_concat(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_sy1() {
        let input = "a*|b";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Character('b'),
            RegexToken::Union,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        let result = st.output;
        assert_eq!(result, expected);
    }

    #[test]
    fn test_sy2() {
        let input = "a*c|b";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Character('c'),
            RegexToken::Concat,
            RegexToken::Character('b'),
            RegexToken::Union,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }

    #[test]
    fn test_sy3() {
        let input = "a*(c|b)";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Character('c'),
            RegexToken::Character('b'),
            RegexToken::Union,
            RegexToken::Concat,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }

    #[test]
    fn test_sy4() {
        let input = "(a*)(c|b)";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Kleene,
            RegexToken::Character('c'),
            RegexToken::Character('b'),
            RegexToken::Union,
            RegexToken::Concat,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        let result = st.output;
        assert_eq!(result, expected);
    }

    #[test]
    fn test_sy5() {
        let input = "ab*c";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Character('b'),
            RegexToken::Kleene,
            RegexToken::Concat,
            RegexToken::Character('c'),
            RegexToken::Concat,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }

    #[test]
    fn test_sy6() {
        let input = "a(b|c)d";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::Character('b'),
            RegexToken::Character('c'),
            RegexToken::Union,
            RegexToken::Concat,
            RegexToken::Character('d'),
            RegexToken::Concat,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }

    #[test]
    fn test_sy_char_class() {
        let input = "[a-c]";
        let expected = vec![RegexToken::CharClass(vec!['a', 'b', 'c'])];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }

    #[test]
    fn test_sy_char_class_concat() {
        let input = "a[0-9]b";
        let expected = vec![
            RegexToken::Character('a'),
            RegexToken::CharClass(vec!['0', '1', '2', '3', '4', '5', '6', '7', '8', '9']),
            RegexToken::Concat,
            RegexToken::Character('b'),
            RegexToken::Concat,
        ];
        let mut st = ShuntingYard::new(input);
        st.to_rpn();
        assert_eq!(st.output, expected);
    }
}
