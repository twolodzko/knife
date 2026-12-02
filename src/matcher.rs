use crate::parser::{self, Error};
use std::{
    cmp::Ordering,
    iter::{Enumerate, Skip, Take},
    str::FromStr,
};

/// The indexes to be matched
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pattern {
    Value(usize),
    Range(usize, usize),
}

impl Pattern {
    /// Smallest index in the pattern
    fn min(self) -> usize {
        use Pattern::{Range, Value};
        match self {
            Value(val) => val,
            Range(val, _) => val,
        }
    }

    /// Largest index in the pattern
    fn max(self) -> usize {
        use Pattern::{Range, Value};
        match self {
            Value(val) => val,
            Range(_, val) => val,
        }
    }
}

/// Matches the pattern iteratively, in linear time or faster
#[derive(Debug, PartialEq, Clone)]
pub struct Matcher {
    position: usize,
    pattern: Vec<Pattern>,
    min: usize,
    max: usize,
}

impl Matcher {
    /// Create new `Matcher`
    pub fn new(mut pattern: Vec<Pattern>) -> Self {
        // the patterns need to be sorted if we want to iterate over them
        pattern.sort_by_key(|x| x.min());

        // the bounds are known
        let min = pattern.iter().map(|x| x.min()).min().unwrap_or(0);
        let max = pattern.iter().map(|x| x.max()).max().unwrap_or(usize::MAX);

        Self {
            position: 0,
            pattern,
            min,
            max,
        }
    }

    /// Filter specific fields from a string
    pub fn filter<'a>(&mut self, chunks: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
        self.position = 0;
        self.iter(chunks).collect()
    }

    /// Check if pattern contains the `index`
    fn contains(&mut self, index: usize) -> bool {
        let Some(pattern) = self.pattern.get(self.position) else {
            // exhausted the patterns
            return false;
        };
        match pattern {
            Pattern::Value(val) => match index.cmp(val) {
                Ordering::Less => {
                    // index is not yet there
                    false
                }
                Ordering::Equal => {
                    // it's a match, move to the next pattern
                    self.position += 1;
                    true
                }
                Ordering::Greater => {
                    // check the next pattern
                    self.position += 1;
                    self.contains(index)
                }
            },
            Pattern::Range(min, max) => {
                if index < *min {
                    // index is not yet there
                    false
                } else if index < *max {
                    // within the range
                    true
                } else if index == *max {
                    // reached the boundary, move to the next pattern
                    self.position += 1;
                    true
                } else {
                    // check the next pattern
                    self.position += 1;
                    self.contains(index)
                }
            }
        }
    }

    /// Take iterator and return an iterator returning only the items matching the pattern
    #[inline]
    pub fn iter<'a, I>(&'a mut self, iterable: I) -> Filter<'a, I>
    where
        I: Iterator,
    {
        Filter::new(self, iterable)
    }
}

/// Iterator returning the items filtered using the `Matcher`
pub struct Filter<'a, I>
where
    I: Iterator,
{
    matcher: &'a mut Matcher,
    iterable: Skip<Take<Enumerate<I>>>,
}

impl<'a, I: Iterator> Filter<'a, I> {
    fn new(matcher: &'a mut Matcher, iterable: I) -> Self {
        let iterable = iterable
            .enumerate()
            // optimization: skip indexes outside of the range of any pattern
            .take(matcher.max.saturating_add(1))
            .skip(matcher.min);
        Self { matcher, iterable }
    }
}

impl<'a, I: Iterator> Iterator for Filter<'a, I> {
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        let (index, value) = self.iterable.next()?;
        if self.matcher.contains(index) {
            Some(value)
        } else {
            // skip this item, try the next one
            self.next()
        }
    }
}

impl FromStr for Matcher {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::new(parser::from_str(s)?))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Matcher,
        Pattern::{self, Range, Value},
    };
    use std::str::FromStr;
    use test_case::test_case;

    #[test_case(&[], 0, false; "empty")]
    #[test_case(&[Value(5)], 0, false; "smaller than value")]
    #[test_case(&[Value(5)], 5, true; "equal than value")]
    #[test_case(&[Value(5)], 6, false; "higher than value")]
    #[test_case(&[Range(3, 5)], 2, false; "smaller than range min")]
    #[test_case(&[Range(3, 5)], 3, true; "equal to range min")]
    #[test_case(&[Range(3, 5)], 4, true; "within the range")]
    #[test_case(&[Range(3, 5)], 5, true; "equal to range max")]
    #[test_case(&[Range(3, 5)], 6, false; "higher than range max")]
    #[test_case(&[Value(1), Value(2), Value(3)], 1, true; "matched by first value")]
    #[test_case(&[Value(1), Value(2), Value(3)], 2, true; "matched by second value")]
    #[test_case(&[Value(1), Value(2), Value(3)], 3, true; "matched by third value")]
    #[test_case(&[Range(1, 3), Range(5, 7)], 0, false; "smaller than any range")]
    #[test_case(&[Range(1, 3), Range(5, 7)], 2, true; "matched by first range")]
    #[test_case(&[Range(1, 3), Range(5, 7)], 6, true; "matched by second range")]
    #[test_case(&[Range(1, 3), Range(5, 7)], 9, false; "higher than any range")]
    #[test_case(&[Range(1, 3), Range(5, 7)], 4, false; "higher than first range and lower than second")]
    #[test_case(&[Range(1, 3), Value(5), Range(6, 7)], 5, true; "matched by value in mixed patterns")]
    #[test_case(&[Range(1, 3), Value(5), Range(6, 7)], 6, true; "matched by second range in mixed patterns")]
    fn contains(pattern: &[Pattern], example: usize, expected: bool) {
        let mut matcher = Matcher::new(pattern.to_vec());
        assert_eq!(matcher.contains(example), expected);
    }

    #[test]
    fn lower_than_any_value() {
        let mut matcher = Matcher::new(vec![Value(1), Value(2), Value(3)]);
        assert!(!matcher.contains(0), "not matched");
        assert_eq!(matcher.position, 0, "index not incremented");
    }

    #[test]
    fn higher_than_any_value() {
        let mut matcher = Matcher::new(vec![Value(1), Value(2), Value(3)]);
        assert!(!matcher.contains(6), "not matched");
        assert_eq!(matcher.position, 3, "index was incremented");

        assert!(!matcher.contains(7), "not matched");
        assert_eq!(matcher.position, 3, "index was not incremented again");
    }

    #[test]
    fn patterns_overlap() {
        let mut matcher = Matcher::new(vec![Value(2), Value(2), Value(2)]);

        assert!(matcher.contains(2), "first value was correctly matched");
        assert_eq!(matcher.position, 1, "index was incremented");

        assert!(
            !matcher.contains(3),
            "second value was correctly not matched"
        );
        assert_eq!(matcher.position, 3, "indexes were skipped as expected");
    }

    #[test_case(&[], &[false, false, false, false, false, false, false, false, false, false]; "empty")]
    #[test_case(&[Value(0)], &[true, false, false, false, false, false, false, false, false, false]; "value was first")]
    #[test_case(&[Value(9)], &[false, false, false, false, false, false, false, false, false, true]; "value was last")]
    #[test_case(&[Range(0, 2)], &[true, true, true, false, false, false, false, false, false, false]; "range subset at beginning")]
    #[test_case(&[Range(3, 5)], &[false, false, false, true, true, true, false, false, false, false]; "range subset at middle")]
    #[test_case(&[Range(8, 12)], &[false, false, false, false, false, false, false, false, true, true]; "range subset at tail")]
    #[test_case(&[Range(0, 9)], &[true, true, true, true, true, true, true, true, true, true]; "whole range")]
    #[test_case(&[Range(0, 100)], &[true, true, true, true, true, true, true, true, true, true]; "could be more")]
    #[test_case(&[Range(20, 50)], &[false, false, false, false, false, false, false, false, false, false]; "range was outside")]
    #[test_case(
        &[Value(2), Value(5)],
        &[false, false, true, false, false, true, false, false, false, false];
        "two values")
    ]
    #[test_case(
        &[Value(4), Value(13)],
        &[false, false, false, false, true, false, false, false, false, false];
        "two values but one matched")
    ]
    #[test_case(
        &[Value(2), Range(3, 5)],
        &[false, false, true, true, true, true, false, false, false, false];
        "value and range")
    ]
    #[test_case(
        &[Range(2, 5), Range(7, 8)],
        &[false, false, true, true, true, true, false, true, true, false];
        "two ranges")
    ]
    #[test_case(
        &[Range(2, 4), Range(3, 5)],
        &[false, false, true, true, true, true, false, false, false, false];
        "overlapping ranges")
    ]
    #[test_case(
        // patterns are sorted by min, so in case of overlaps this can happen
        &[Value(1), Range(1, 3), Value(1), Range(1, 5), Range(1, 4)],
        &[false, true, true, true, true, true, false, false, false, false];
        "edge case pattern")
    ]
    fn match_whole_pattern(pattern: &[Pattern], expected: &[bool]) {
        let mut matcher = Matcher::new(pattern.to_vec());
        let result: Vec<bool> = (0..=9).map(|x| matcher.contains(x)).collect();
        assert_eq!(&result, expected);
    }

    #[test_case(&[], &[]; "empty")]
    #[test_case(&[Value(5)], &[5]; "single value")]
    #[test_case(&[Range(2, 5)], &[2, 3, 4, 5]; "subset")]
    #[test_case(&[Range(7, 12)], &[7, 8, 9]; "range exceeds input")]
    #[test_case(&[Range(2, 4), Range(7, 8)], &[2, 3, 4, 7, 8]; "two ranges")]
    fn filter(pattern: &[Pattern], expected: &[u32]) {
        let matcher = &mut Matcher::new(pattern.to_vec());
        let filter = matcher.iter(0..=9);
        let result: Vec<u32> = filter.collect();
        assert_eq!(result, expected);
    }

    #[test_case("1", "Mary had a little lamb.", &["Mary"]; "single field exists")]
    #[test_case("10", "Mary had a little lamb.", &[]; "field does not exist")]
    #[test_case("3-4", "Mary had a little lamb.", &["a", "little"]; "exists in range")]
    #[test_case("1, 3-4", "Mary had a little lamb.", &["Mary", "a", "little"]; "exists in mixed")]
    #[test_case("4-", "Mary had a little lamb.", &["little", "lamb."]; "take tail")]
    #[test_case("5", "Mary had a little lamb.", &["lamb."]; "last one")]
    fn extract(spec: &str, example: &str, expected: &[&str]) {
        let knife = &mut Matcher::from_str(spec).unwrap();
        let chunks = example.split_whitespace();
        assert_eq!(knife.filter(chunks), expected);
    }
}
