use std::collections::{BTreeSet, VecDeque};

use crate::automata::shunting_yard::{RegexToken, regex_to_atoms};

/// Represents a transition in a Non-deterministic Finite Automaton (NFA).
///
/// An `Arrow` can be either an epsilon transition (`Epsilon`), which requires no input,
/// or a labeled transition (`Labeled`), which requires a specific character to move to the next state.
#[derive(Clone, Copy, Debug)]
pub enum Arrow {
    Epsilon(usize),
    Labeled((char, usize)),
}

impl Arrow {
    fn get_label(&self) -> Option<char> {
        match self {
            Arrow::Epsilon(_) => None,
            Arrow::Labeled((c, _)) => Some(*c),
        }
    }

    /// Shifts the target state of the arrow by a given amount.
    /// This is used when combining automata to adjust state indices.
    pub fn move_target(&self, shift: usize) -> Arrow {
        match self {
            Arrow::Epsilon(t) => Arrow::Epsilon(t + shift),
            Arrow::Labeled((l, t)) => Arrow::Labeled((*l, t + shift)),
        }
    }

    /// Returns the target state if the arrow is an empty transition.
    pub fn epsilon(&self) -> Option<usize> {
        match self {
            Arrow::Epsilon(t) => Some(*t),
            Arrow::Labeled(_) => None,
        }
    }

    /// Returns the target state if the arrow is a labeled transition and the
    /// given character matches the label.
    pub fn accept(&self, char: &char) -> Option<usize> {
        match self {
            Arrow::Epsilon(_) => None,
            Arrow::Labeled((l, t)) => {
                if l == char {
                    Some(*t)
                } else {
                    None
                }
            }
        }
    }

    #[allow(dead_code)]
    fn to_graphviz(&self, source: usize) -> String {
        match self {
            Arrow::Epsilon(target) => format!("{} -> {} [label={}]", source, target, "ε"),
            Arrow::Labeled((label, target)) => {
                format!("{} -> {} [label={}]", source, target, label)
            }
        }
    }
}

/// Represents a Non-deterministic Finite Automaton (NFA).
///
/// The automaton is defined by a table of transitions, the starting state, and the final state.
#[derive(Debug, Clone)]
pub struct NDFA {
    /// Table of transitions, each row represents a state.
    pub table: NDTable,
    pub initial_state: usize,
    pub final_state: usize,
}

#[derive(Debug, Clone)]
pub struct NDTable(pub Vec<Vec<Arrow>>);

impl NDTable {
    pub fn get_alphabet(&self) -> BTreeSet<char> {
        self.0
            .iter()
            .flat_map(|row| row.iter().filter_map(|a| a.get_label()))
            .collect()
    }
    ///
    /// Simulates one step of the NFA, moving from the current set of states
    /// based on a single character input. Epsilon transitions are not followed.
    pub fn simulate_non_empty_step(&self, states: &BTreeSet<usize>, char: char) -> BTreeSet<usize> {
        states
            .iter()
            .flat_map(|state| {
                self.0[*state]
                    .iter()
                    .filter_map(|arrow| arrow.accept(&char))
            })
            .collect()
    }

    pub fn move_c(&self, states: &BTreeSet<usize>, char: char) -> BTreeSet<usize> {
        self.epsilon_closure(&self.simulate_non_empty_step(states, char))
    }

    /// Computes the epsilon closure of a set of states.
    ///
    /// This finds all states reachable from the initial set of states by following
    /// only epsilon transitions.
    pub fn epsilon_closure(&self, states: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut unchecked: BTreeSet<usize> = BTreeSet::from_iter(states.clone());

        let mut checked: BTreeSet<usize> = BTreeSet::new();

        while !unchecked.is_empty() {
            let state = unchecked.pop_first().unwrap();
            checked.insert(state);
            for new_state in self.0[state].iter().filter_map(|arrow| arrow.epsilon()) {
                if !unchecked.contains(&new_state) & !checked.contains(&new_state) {
                    unchecked.insert(new_state);
                }
            }
        }

        checked
    }

    pub fn worklist(&self, initial_state: usize) -> BTreeSet<BTreeSet<usize>> {
        let alphabet = self.get_alphabet();
        let mut unchecked: BTreeSet<BTreeSet<usize>> = BTreeSet::new();
        let mut checked: BTreeSet<BTreeSet<usize>> = BTreeSet::new();

        let initial_state = self.epsilon_closure(&BTreeSet::from([initial_state]));

        unchecked.insert(initial_state.clone());

        while !unchecked.is_empty() {
            let state = unchecked.pop_first().unwrap();
            checked.insert(state.clone());

            for c in &alphabet {
                let move_c = self.move_c(&state, *c);

                if !move_c.is_empty() & !checked.contains(&move_c) {
                    unchecked.insert(move_c);
                }
            }
        }
        checked
    }

    pub fn table_from_groups(&self, groups: &[BTreeSet<usize>]) -> Vec<Vec<(char, usize)>> {
        let alphabet = self.get_alphabet();

        groups
            .iter()
            .map(|source| {
                alphabet
                    .iter()
                    .filter_map(|c| {
                        groups
                            .binary_search(&self.move_c(source, *c))
                            .ok()
                            .map(|target| (*c, target))
                    })
                    .collect()
            })
            .collect()
    }
}

impl NDFA {
    pub fn worklist(&self) -> (Vec<Vec<(char, usize)>>, usize, BTreeSet<usize>) {
        let initial_state = self
            .table
            .epsilon_closure(&BTreeSet::from([self.initial_state]));
        let checked: Vec<BTreeSet<usize>> = self
            .table
            .worklist(self.initial_state)
            .into_iter()
            .collect();

        let table = self.table.table_from_groups(&checked);

        let final_states = checked
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.contains(&self.final_state).then_some(i))
            .collect();

        (
            table,
            checked.binary_search(&initial_state).unwrap(),
            final_states,
        )
    }

    /// Creates a new NFA that accepts a single character.
    fn from_char(c: char) -> NDFA {
        NDFA {
            table: NDTable(vec![vec![Arrow::Labeled((c, 1))], vec![]]),
            initial_state: 0,
            final_state: 1,
        }
    }

    fn from_char_class(chars: &[char]) -> NDFA {
        let arrows = chars.iter().map(|c| Arrow::Labeled((*c, 1))).collect();

        NDFA {
            table: NDTable(vec![arrows, vec![]]),
            initial_state: 0,
            final_state: 1,
        }
    }

    /// Creates an NFA from a regular expression string by first converting the
    /// regex to a sequence of `Atom`s using the Shunting-yard algorithm.
    pub fn from_regex(regex: &str) -> NDFA {
        NDFA::from_atoms(regex_to_atoms(regex))
    }

    /// Constructs an NFA from a sequence of `Atom`s in postfix notation.
    /// This is the core of Thompson's construction.
    // TODO: Improve error handling, remove `unwraps` and `unreachables`
    fn from_atoms(atoms: VecDeque<RegexToken>) -> NDFA {
        let mut automatons: Vec<NDFA> = vec![];

        for atom in atoms {
            match atom {
                RegexToken::Kleene => {
                    let last = automatons.pop().unwrap();
                    automatons.push(kleene(&last));
                }
                RegexToken::Concat => {
                    let first = automatons.pop().unwrap();
                    let second = automatons.pop().unwrap();
                    automatons.push(concat(&second, &first));
                }
                RegexToken::Union => {
                    let first = automatons.pop().unwrap();
                    let second = automatons.pop().unwrap();
                    automatons.push(union(&second, &first));
                }
                RegexToken::Character(c) => automatons.push(NDFA::from_char(c)),
                RegexToken::PositiveClosure => {
                    let last = automatons.pop().unwrap();
                    automatons.push(positive_clousure(&last));
                }
                RegexToken::Optional => {
                    let last = automatons.pop().unwrap();
                    automatons.push(optional(&last));
                }
                // This should not ocurr, since the Shunting Yard algorithm
                // removes parens.
                // TODO: Improve error handling
                RegexToken::OpenParen => unreachable!(),
                RegexToken::CloseParen => unreachable!(),
                RegexToken::CharClass(chars) => {
                    automatons.push(NDFA::from_char_class(&chars));
                }
            }
        }

        automatons.pop().unwrap()
    }

    /// Determines if the automaton accepts a given input string.
    ///
    /// The simulation proceeds by iteratively calculating the epsilon closure
    /// and then performing a character-based step for each character in the input.
    pub fn accept(&self, input: &str) -> bool {
        let mut states = BTreeSet::from([self.initial_state]);

        for char in input.chars() {
            states = self.table.epsilon_closure(&states);
            states = self.table.simulate_non_empty_step(&states, char);
        }
        states = self.table.epsilon_closure(&states);

        states.contains(&self.final_state)
    }

    pub fn to_graphviz(&self) -> String {
        let preamble = r#"digraph {
rankdir = LR;
ranksep = .75;
    node [shape=circle style=filled]
    start [shape=none, label="start", style=""]
"#;

        let arrows: Vec<String> = self
            .table
            .0
            .iter()
            .enumerate()
            .flat_map(|(source, trans)| trans.iter().map(move |a| a.to_graphviz(source)))
            .collect();

        let final_state = format!("{} [shape=doublecircle]", self.final_state);

        format!(
            "{}\n{}\nstart->{}\n{}\n}}",
            preamble,
            final_state,
            self.initial_state,
            arrows.join("\n")
        )
    }
}

/// Utility function to append the tables of two NFAs.
///
/// The states of the `right` automaton are shifted to avoid conflicts with the
/// `left` automaton's states.
fn append_tables(left: &NDTable, right: &NDTable) -> NDTable {
    NDTable(
        [
            left.0.clone(),
            right
                .0
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|arrow| arrow.move_target(left.0.len()))
                        .collect()
                })
                .collect(),
        ]
        .concat(),
    )
}

/// Applies the Kleene star operator (`*`) to an automaton.
///
/// Creates a new NFA that accepts zero or more repetitions of the language
/// accepted by the original automaton.
fn kleene(automaton: &NDFA) -> NDFA {
    let mut automaton = automaton.clone();
    let old_len = automaton.table.0.len();

    // Add epsilon transition from the old final state to the new final state
    automaton.table.0[automaton.final_state].push(Arrow::Epsilon(old_len));

    // Add epsilon transition from the new start state to the old start state
    automaton
        .table
        .0
        .push(vec![Arrow::Epsilon(automaton.initial_state)]);

    // Update start and final states to the new ones
    automaton.initial_state = old_len;
    automaton.final_state = old_len;
    automaton
}

/// Applies the positive closure operator (`+`) to an automaton.
///
/// Creates a new NFA that accepts one or more repetitions of the language
/// accepted by the original automaton.
fn positive_clousure(automaton: &NDFA) -> NDFA {
    let mut automaton = automaton.clone();

    // Add an epsilon transition from the final state back to the starting state
    automaton.table.0[automaton.final_state].push(Arrow::Epsilon(automaton.initial_state));

    automaton
}

/// Applies the optionality operator (`?`) to an automaton.
///
/// Creates a new NFA that accepts zero or one occurrence of the language
/// accepted by the original automaton.
fn optional(automaton: &NDFA) -> NDFA {
    let mut automaton = automaton.clone();

    let old_start = automaton.initial_state;
    let old_final = automaton.final_state;

    let new_start = automaton.table.0.len();
    let new_final = new_start + 1;

    automaton
        .table
        .0
        .push(vec![Arrow::Epsilon(old_start), Arrow::Epsilon(new_final)]);
    automaton.table.0.push(Vec::new());

    automaton.table.0[old_final].push(Arrow::Epsilon(new_final));

    automaton.initial_state = new_start;
    automaton.final_state = new_final;
    automaton
}

/// Applies the union operator (`|`) to two automata.
///
/// Creates a new NFA that accepts the union of the languages accepted by the
/// two original automata.
fn union(left: &NDFA, right: &NDFA) -> NDFA {
    let mut joined = append_tables(&left.table, &right.table);

    let left_len = left.table.0.len();
    let joined_len = joined.0.len();
    let starting = joined_len;
    let final_state = joined_len + 1;

    // Add epsilon transitions from old final states to the new final state
    joined.0[joined_len - 1].push(Arrow::Epsilon(final_state));
    joined.0[left.final_state].push(Arrow::Epsilon(final_state));

    // Add epsilon transitions from the new start state to the old start states
    joined.0.push(vec![
        Arrow::Epsilon(left.initial_state),
        Arrow::Epsilon(right.initial_state + left_len),
    ]);

    // Add final state
    joined.0.push(vec![]);

    NDFA {
        table: joined,
        initial_state: starting,
        final_state,
    }
}

/// Applies the concatenation operator to two automata.
///
/// Creates a new NFA that accepts the language formed by concatenating the
/// languages accepted by the two original automata.
fn concat(left: &NDFA, right: &NDFA) -> NDFA {
    let mut joined = append_tables(&left.table, &right.table);

    let final_state = right.final_state + left.table.0.len();

    // Add an epsilon transition from the first automaton's final state to the
    // second automaton's start state.
    joined.0[left.final_state].push(Arrow::Epsilon(right.initial_state + left.table.0.len()));

    NDFA {
        table: joined,
        initial_state: left.initial_state,
        final_state,
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_epsilon_closure() {
        let arrow = Arrow::Epsilon(1);
        let aut = NDFA {
            table: NDTable(vec![vec![arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };
        let ec = aut.table.epsilon_closure(&BTreeSet::from([0]));

        assert_eq!(BTreeSet::from([0, 1]), ec);
    }

    #[test]
    fn test_char_a() {
        let arrow = Arrow::Labeled(('a', 1));
        let aut = NDFA {
            table: NDTable(vec![vec![arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };

        assert!(aut.accept(&"a"));
        assert!(!aut.accept(&"b"));
        assert!(!aut.accept(&"ab"));
    }

    #[test]
    fn test_ab() {
        let a_arrow = Arrow::Labeled(('a', 1));
        let b_arrow = Arrow::Labeled(('b', 2));
        let aut = NDFA {
            table: NDTable(vec![vec![a_arrow], vec![b_arrow], vec![]]),
            initial_state: 0,
            final_state: 2,
        };

        assert!(!aut.accept(&"a"));
        assert!(!aut.accept(&"b"));
        assert!(aut.accept(&"ab"));
    }

    #[test]
    fn test_concat() {
        let a_arrow = Arrow::Labeled(('a', 1));
        let b_arrow = Arrow::Labeled(('b', 1));
        let aut1 = NDFA {
            table: NDTable(vec![vec![a_arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };
        let aut2 = NDFA {
            table: NDTable(vec![vec![b_arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };

        let aut = concat(&aut1, &aut2);

        assert!(!aut.accept(&"a"));
        assert!(!aut.accept(&"b"));
        assert!(aut.accept(&"ab"));
    }

    #[test]
    fn test_or() {
        let a_arrow = Arrow::Labeled(('a', 1));
        let b_arrow = Arrow::Labeled(('b', 1));
        let aut1 = NDFA {
            table: NDTable(vec![vec![a_arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };
        let aut2 = NDFA {
            table: NDTable(vec![vec![b_arrow], vec![]]),
            initial_state: 0,
            final_state: 1,
        };

        let aut = union(&aut1, &aut2);

        dbg!(&aut);

        assert!(aut.accept(&"a"));
        assert!(aut.accept(&"b"));
        assert!(!aut.accept(&"ab"));
        assert!(!aut.accept(&"c"));
    }

    #[test]
    fn single_char() {
        let a = NDFA::from_char('a');
        let b = NDFA::from_char('b');

        assert!(a.accept("a"));
        assert!(!a.accept("b"));
        assert!(!b.accept("a"));
        assert!(b.accept("b"));
    }

    #[test]
    fn concat_and_or() {
        let a = NDFA::from_char('a');
        let b = NDFA::from_char('b');
        let c = NDFA::from_char('c');

        let ab = concat(&a, &b);

        let ab_or_c = union(&ab, &c);

        assert!(ab.accept("ab"));
        assert!(ab_or_c.accept("ab"));
        assert!(ab_or_c.accept("c"));
    }

    #[test]
    fn multi_concat() {
        let a = NDFA::from_char('a');

        let mut aut = NDFA {
            table: NDTable(vec![]),
            initial_state: 0,
            final_state: 0,
        };
        for _ in 0..5 {
            aut = concat(&aut, &a);
        }

        assert!(aut.accept("aaaaa"));
        assert!(!aut.accept("aaaa"));
        assert!(!aut.accept("aaaaaa"));
    }

    #[test]
    fn test_kleene() {
        let a = NDFA::from_char('a');

        let a_kleene = kleene(&a);

        assert!(a_kleene.accept(""));
        assert!(a_kleene.accept("a"));
        assert!(a_kleene.accept("aa"));
        assert!(a_kleene.accept("aaaaaaa"));
        assert!(!a_kleene.accept("ab"));
    }

    #[test]
    fn test_positive_clousure() {
        let a = NDFA::from_char('a');

        let aut = positive_clousure(&a);

        assert!(!aut.accept(""));
        assert!(aut.accept("a"));
        assert!(aut.accept("aa"));
        assert!(aut.accept("aaaaaaa"));
        assert!(!aut.accept("ab"));
    }

    #[test]
    fn test_zero_or_one() {
        let a = NDFA::from_char('a');

        let aut = optional(&a);

        assert!(aut.accept(""));
        assert!(aut.accept("a"));
        assert!(!aut.accept("aa"));
        assert!(!aut.accept("aaaaaaa"));
        assert!(!aut.accept("ab"));
        assert!(!aut.accept("b"));
    }

    #[test]
    fn test_automaton_from_atoms() {
        let aut = NDFA::from_atoms(regex_to_atoms("a*|b"));

        assert!(aut.accept(""));
        assert!(aut.accept("b"));
        assert!(aut.accept("a"));
        assert!(aut.accept("aa"));
    }

    #[test]
    fn test_automaton_from_regex() {
        let aut = NDFA::from_regex("((a*|b)c)*");

        assert!(aut.accept(""));
        assert!(aut.accept("bc"));
        assert!(aut.accept("aaaac"));
        assert!(aut.accept("aaaacbc"));
        assert!(!aut.accept("aa"));
    }

    #[test]
    fn test_plus() {
        let aut = NDFA::from_regex("a+");

        assert!(aut.accept("a"));
        assert!(aut.accept("aa"));
        assert!(aut.accept("aaaa"));
        assert!(!aut.accept(""));
        assert!(!aut.accept("b"));
    }

    #[test]
    fn test_optional() {
        let aut = NDFA::from_regex("a?");

        assert!(aut.accept(""));
        assert!(aut.accept("a"));
        assert!(!aut.accept("aa"));
        assert!(!aut.accept("b"));
    }

    #[test]
    fn test_union() {
        let aut = NDFA::from_regex("a|b");

        assert!(aut.accept("a"));
        assert!(aut.accept("b"));
        assert!(!aut.accept(""));
        assert!(!aut.accept("c"));
        assert!(!aut.accept("ab"));
    }

    #[test]
    fn test_precedence_concat_over_union() {
        let aut = NDFA::from_regex("ab|c");

        assert!(aut.accept("ab"));
        assert!(aut.accept("c"));
        assert!(!aut.accept("a"));
        assert!(!aut.accept("b"));
        assert!(!aut.accept("ac"));
    }

    #[test]
    fn test_precedence_kleen_over_concat() {
        let aut = NDFA::from_regex("ab*c");

        assert!(aut.accept("ac"));
        assert!(aut.accept("abc"));
        assert!(aut.accept("abbbc"));
        assert!(!aut.accept("a"));
        assert!(!aut.accept("c"));
        assert!(!aut.accept("ab"));
        assert!(!aut.accept("bc"));
    }

    #[test]
    fn test_grouping_kleene() {
        let aut = NDFA::from_regex("(a|b)*");

        assert!(aut.accept(""));
        assert!(aut.accept("a"));
        assert!(aut.accept("b"));
        assert!(aut.accept("aa"));
        assert!(aut.accept("bb"));
        assert!(aut.accept("ab"));
        assert!(aut.accept("ba"));
        assert!(aut.accept("bababa"));
        assert!(!aut.accept("c"));
        assert!(!aut.accept("ac"));
        assert!(!aut.accept("bc"));
    }

    #[test]
    fn test_concat_with_group_union() {
        let aut = NDFA::from_regex("a(b|c)d");

        assert!(aut.accept("abd"));
        assert!(aut.accept("acd"));
        assert!(!aut.accept("ad"));
        assert!(!aut.accept("abcd"));
        assert!(!aut.accept("abd d"));
    }

    #[test]
    fn test_complex_nesting() {
        let aut = NDFA::from_regex("a(b*|c+)?d");

        assert!(aut.accept("ad"));
        assert!(aut.accept("abd"));
        assert!(aut.accept("abbbd"));
        assert!(aut.accept("acd"));
        assert!(aut.accept("acccd"));
        assert!(!aut.accept("a c d"));
        assert!(!aut.accept("abcd"));
        assert!(!aut.accept("abbc"));
    }

    #[test]
    fn test_nested_kleene() {
        let aut = NDFA::from_regex("(a*)*");

        assert!(aut.accept(""));
        assert!(aut.accept("a"));
        assert!(aut.accept("aa"));
        assert!(!aut.accept("b"));
    }

    #[test]
    fn test_optional_inside_concat() {
        let aut = NDFA::from_regex("a(b?)c");

        assert!(aut.accept("ac"));
        assert!(aut.accept("abc"));
        assert!(!aut.accept("a"));
        assert!(!aut.accept("c"));
        assert!(!aut.accept("ab"));
        assert!(!aut.accept("bc"));
    }

    #[test]
    fn test_contains_at_least_one_a() {
        let aut = NDFA::from_regex("(a|b)*a(a|b)*");

        let accepted = ["a", "aa", "ab", "ba", "bab", "bbaabb"];
        let rejected = ["", "b", "bb", "bbbb"];

        for input in accepted {
            assert!(aut.accept(input));
        }
        for input in rejected {
            assert!(!aut.accept(input));
        }
    }

    #[test]
    fn test_from_char_class() {
        let aut = NDFA::from_char_class(&['a', 'b', 'c']);

        assert!(aut.accept("a"));
        assert!(aut.accept("b"));
        assert!(aut.accept("c"));
        assert!(!aut.accept("d"));
        assert!(!aut.accept(""));
        assert!(!aut.accept("ab"));
    }
    #[test]
    fn test_char_class_range() {
        let aut = NDFA::from_regex("[a-c]+");

        assert!(aut.accept("a"));
        assert!(aut.accept("abc"));
        assert!(aut.accept("ccba"));
        assert!(!aut.accept(""));
        assert!(!aut.accept("d"));
        assert!(!aut.accept("abd"));
    }

    #[test]
    fn test_negated_char_class() {
        let aut = NDFA::from_regex("[^a]");

        assert!(aut.accept(" "));
        assert!(aut.accept("~"));
        assert!(!aut.accept("a"));
        assert!(!aut.accept("\n"));
    }

    #[test]
    fn test_negated_char_class_in_context() {
        let aut = NDFA::from_regex("x[^ab]y");

        assert!(aut.accept("xcy"));
        assert!(aut.accept("x y"));
        assert!(!aut.accept("xay"));
        assert!(!aut.accept("xby"));
        assert!(!aut.accept("xy"));
    }
    #[test]
    fn test_escaped_literals() {
        assert!(NDFA::from_regex(r"\\").accept("\\"));
        assert!(NDFA::from_regex(r"\[").accept("["));
        assert!(NDFA::from_regex(r"\]").accept("]"));
    }

    #[test]
    fn test_char_class_escaped_bracket_and_backslash() {
        let bracket = NDFA::from_regex(r"[\]]");
        assert!(bracket.accept("]"));
        assert!(!bracket.accept("["));

        let backslash = NDFA::from_regex(r"[\\]");
        assert!(backslash.accept("\\"));
        assert!(!backslash.accept("/"));
    }

    #[test]
    fn test_char_class_literal_dash() {
        let aut = NDFA::from_regex(r"[a\-c]");

        assert!(aut.accept("a"));
        assert!(aut.accept("-"));
        assert!(aut.accept("c"));
        assert!(!aut.accept("b"));
    }

    #[test]
    fn leading_zero_is_not_part_of_integer_regex() {
        let ndfa = NDFA::from_regex("0|[1-9][0-9]*");

        assert!(ndfa.accept("0"));
        assert!(ndfa.accept("1"));
        assert!(ndfa.accept("10"));
        assert!(!ndfa.accept("01"));
    }

    #[test]
    fn optional_does_not_expose_inner_loop() {
        let ndfa = NDFA::from_regex(r"a(xy+)?");

        assert!(ndfa.accept("axy"));
        assert!(ndfa.accept("axyyyy"));
        // This should be rejected, because it doesnt have a 'x' after 'a'
        assert!(!ndfa.accept("ay"));
    }

    #[test]
    fn reject_leading_zero() {
        let ndfa = NDFA::from_regex(r"0(\.[0-9]+)?");

        assert!(!ndfa.accept("01"));
    }

    #[test]
    fn optional_exponent_does_not_expose_digits() {
        let ndfa = NDFA::from_regex(r"1([eE][+-]?[0-9]+)?");

        assert!(ndfa.accept("1"));
        assert!(ndfa.accept("1e10"));
        assert!(!ndfa.accept("10"));
    }
}
