use super::*;

/// Provides validation methods for Chinese ID card numbers.
impl ChineseIdCard {
    /// Validates a Chinese ID card number directly from its raw ASCII bytes.
    ///
    /// # Arguments
    ///
    /// - `&[u8]` - Candidate ID card number bytes.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    fn is_valid_id_bytes(bytes: &[u8]) -> bool {
        let Ok(arr): Result<&[u8; ID_CARD_LEN], _> = bytes.try_into() else {
            return false;
        };
        let mut sum: u16 = 0;
        let mut invalid: u8 = 0;
        let mut idx: usize = 0;
        while idx < ID_BODY_LEN {
            let digit: u8 = arr[idx].wrapping_sub(ASCII_ZERO);
            invalid |= u8::from(digit > 9);
            sum += u16::from(digit) * u16::from(WEIGHTS[idx]);
            idx += 1;
        }
        if invalid != 0 {
            return false;
        }
        CHECK_CODES[(sum % 11) as usize] == arr[ID_BODY_LEN]
    }

    /// Validates whether a given string represents a valid Chinese ID card number.
    ///
    /// # Arguments
    ///
    /// - `T` - Type implementing ToString trait.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    pub fn is_valid_id_number<T>(id_number: T) -> bool
    where
        T: ToString,
    {
        let id_number_string: String = id_number.to_string();
        Self::is_valid_id_bytes(id_number_string.as_bytes())
    }

    /// Checks whether a given string represents an invalid Chinese ID card number.
    ///
    /// # Arguments
    ///
    /// - `T` - Type implementing ToString trait.
    ///
    /// # Returns
    ///
    /// - `bool` - Validation result.
    #[inline(always)]
    pub fn is_invalid_id_number<T>(id_number: T) -> bool
    where
        T: ToString,
    {
        !Self::is_valid_id_number(id_number)
    }
}
