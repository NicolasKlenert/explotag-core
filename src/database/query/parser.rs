use super::{
    builder::QueryBuilderError,
    condition::{PayloadCondition, PayloadConditionType, QueryContextBound},
    element::QueryElement,
    lexer::{Lexer, Token},
};
use crate::database::tag::{date::Date, RangedFromStr};
use crate::database::tag::{manager::TagManager, Payload, PayloadType};

/**
 * After the Lexer, we need to flatten the tokens.
 * - check the id of all identifiers
 * - reduce tokens if necessary (less + equal = lessEqual)
 * - parse data which depends on the database
 * - return query elements
 */

pub struct Parser<'a, T> {
    lexer: Lexer<'a>,
    tagmanager: &'a T,
    current_payload_type: PayloadType,
    current_comparison: Option<PayloadConditionType>,
}

impl<'a, T> Parser<'a, T> {
    pub fn new(tagmanager: &'a T, s: &'a str) -> Self {
        Parser {
            lexer: Lexer::new(s),
            tagmanager,
            current_payload_type: PayloadType::None,
            current_comparison: None,
        }
    }
}

impl<'a, T> Parser<'a, T>
where
    T: TagManager,
{
    fn condition(
        &mut self,
        comparison: PayloadConditionType,
    ) -> Option<Result<QueryElement, QueryBuilderError>> {
        if self.current_comparison.is_some() {
            return Some(Err(QueryBuilderError::MultipleComparisons));
        }
        self.current_comparison = Some(comparison);
        self.payload(comparison)
    }

    fn payload(
        &mut self,
        comparison: PayloadConditionType,
    ) -> Option<Result<PayloadCondition, QueryBuilderError>> {
        Some(match comparison {
            PayloadConditionType::Equal => todo!(),
            PayloadConditionType::NotEqual => todo!(),
            PayloadConditionType::Less => Ok(PayloadCondition::Less(
                self.current_payload_type
                    .parse_token(self.lexer.next_token()?, comparison.bound())?,
            )),
            PayloadConditionType::GreaterOrEqual => Ok(PayloadCondition::GreaterOrEqual(
                self.current_payload_type
                    .parse_token(self.lexer.next_token()?, comparison.bound())?,
            )),
            PayloadConditionType::LessOrEqual => Ok(PayloadCondition::LessOrEqual(
                self.current_payload_type
                    .parse_token(self.lexer.next_token()?, comparison.bound())?,
            )),
            PayloadConditionType::Greater => Ok(PayloadCondition::Greater(
                self.current_payload_type
                    .parse_token(self.lexer.next_token()?, comparison.bound())?,
            )),
            // INCORRECT -> we need two tokens...
            PayloadConditionType::Between => Ok(PayloadCondition::Between(
                self.current_payload_type
                    .parse_token(text, QueryContextBound::Min)?,
                self.current_payload_type
                    .parse_token(text, QueryContextBound::Max)?,
            )),
            PayloadConditionType::NotBetween => todo!(),
            PayloadConditionType::None => Ok(PayloadCondition::None),
        })
    }

    fn date(comparison: PayloadConditionType, date: &str) -> Option<PayloadCondition> {
        todo!()
    }
}

impl<'a, T> Iterator for Parser<'a, T>
where
    T: TagManager,
{
    type Item = Result<QueryElement, QueryBuilderError>;

    fn next(&mut self) -> Option<Self::Item> {
        Some(match self.lexer.next_token()? {
            Token::Ident(name) => {
                let result = self.tagmanager.get(name);
                if let Some((tagid, payload)) = result {
                    self.current_payload_type = payload;
                    Ok(QueryElement::Tag(tagid))
                } else {
                    Err(QueryBuilderError::InvalidTagName)
                }
            }
            Token::Number(number) => todo!(),
            Token::Float(number) => todo!(),
            Token::Date(date) => todo!(),
            Token::Time(time) => todo!(),
            Token::Colon => todo!(),
            Token::BracketOpen => todo!(),
            Token::BracketClose => todo!(),
            Token::Not => todo!(),
            Token::ExistNot => todo!(),
            Token::And => todo!(),
            Token::Or => todo!(),
            Token::Equal => self.condition(PayloadConditionType::Equal)?,
            Token::NotEqual => self.condition(PayloadConditionType::NotEqual)?,
            Token::Less => self.condition(PayloadConditionType::Less)?,
            Token::LessOrEqual => self.condition(PayloadConditionType::LessOrEqual)?,
            Token::Greater => self.condition(PayloadConditionType::Greater)?,
            Token::GreaterOrEqual => self.condition(PayloadConditionType::GreaterOrEqual)?,
            Token::Between => self.condition(PayloadConditionType::Between)?,
            Token::Sort => todo!(),
        })
    }
}
