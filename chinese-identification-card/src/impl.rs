use super::*;

/// Implements lifetime-erased `TypeId` lookup for `PhantomData<T>`.
impl<T: ?Sized> NonStaticTypeId for PhantomData<T> {
    /// Returns the compiler `TypeId` for `T` once lifetimes are erased to `'static`.
    ///
    /// # Returns
    ///
    /// - `TypeId` - Underlying type identifier.
    #[inline(always)]
    fn non_static_type_id(&self) -> TypeId
    where
        Self: 'static,
    {
        TypeId::of::<T>()
    }
}

/// Provides validation methods for Chinese ID card numbers.
impl ChineseIdCard {
    /// Computes the lifetime-erased `TypeId` of `T` for compile-time monomorphized specialization.
    ///
    /// # Returns
    ///
    /// - `TypeId` - Lifetime-erased type identifier of `T`.
    #[inline(always)]
    fn erased_type_id<T: ?Sized>() -> TypeId {
        let marker: PhantomData<T> = PhantomData;
        let dyn_ref: &dyn NonStaticTypeId = &marker;
        // SAFETY: `NonStaticTypeId::non_static_type_id` does not inspect any data or lifetimes;
        // erasing the trait-object lifetime solely queries rustc's structural `TypeId`.
        let static_ref: &(dyn NonStaticTypeId + 'static) = unsafe { transmute(dyn_ref) };
        static_ref.non_static_type_id()
    }

    /// Checks in SWAR whether all 8 bytes in a native `u64` word are ASCII digits `'0'..='9'`.
    ///
    /// # Arguments
    ///
    /// - `u64` - Packed 8-byte ASCII word.
    ///
    /// # Returns
    ///
    /// - `bool` - `true` when every byte is in `b'0'..=b'9'`.
    #[inline(always)]
    fn is_eight_ascii_digits(word: u64) -> bool {
        let non_ascii: u64 = word & 0x8080_8080_8080_8080;
        let lt_zero: u64 = word.wrapping_sub(0x3030_3030_3030_3030);
        let gt_nine: u64 = word.wrapping_add(0x4646_4646_4646_4646);
        let lo_hi: u64 = non_ascii | lt_zero;
        ((lo_hi | gt_nine) & 0x8080_8080_8080_8080) == 0
    }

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
        if bytes.len() != ID_CARD_LEN {
            return false;
        }
        let ptr: *const u8 = bytes.as_ptr();
        let w0: u64 = unsafe { ptr.cast::<u64>().read_unaligned() };
        let w1: u64 = unsafe { ptr.add(8).cast::<u64>().read_unaligned() };
        let d16: u8 = bytes[16].wrapping_sub(ASCII_ZERO);
        if !Self::is_eight_ascii_digits(w0) || !Self::is_eight_ascii_digits(w1) || d16 > 9 {
            return false;
        }
        let sum: u32 = u32::from(bytes[0] - ASCII_ZERO) * 7
            + u32::from(bytes[1] - ASCII_ZERO) * 9
            + u32::from(bytes[2] - ASCII_ZERO) * 10
            + u32::from(bytes[3] - ASCII_ZERO) * 5
            + u32::from(bytes[4] - ASCII_ZERO) * 8
            + u32::from(bytes[5] - ASCII_ZERO) * 4
            + u32::from(bytes[6] - ASCII_ZERO) * 2
            + u32::from(bytes[7] - ASCII_ZERO)
            + u32::from(bytes[8] - ASCII_ZERO) * 6
            + u32::from(bytes[9] - ASCII_ZERO) * 3
            + u32::from(bytes[10] - ASCII_ZERO) * 7
            + u32::from(bytes[11] - ASCII_ZERO) * 9
            + u32::from(bytes[12] - ASCII_ZERO) * 10
            + u32::from(bytes[13] - ASCII_ZERO) * 5
            + u32::from(bytes[14] - ASCII_ZERO) * 8
            + u32::from(bytes[15] - ASCII_ZERO) * 4
            + u32::from(d16) * 2;
        let q: u32 = (sum * 2979) >> 15;
        let rem: usize = (sum - q * 11) as usize;
        let _: [u8; 17] = WEIGHTS;
        CHECK_CODES[rem] == bytes[ID_BODY_LEN]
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
        let tid: TypeId = Self::erased_type_id::<T>();
        if size_of::<T>() == size_of::<&str>() && tid == TypeId::of::<&'static str>() {
            let slice: &str = unsafe { *(&id_number as *const T).cast::<&str>() };
            return Self::is_valid_id_bytes(slice.as_bytes());
        }
        if size_of::<T>() == size_of::<&String>() && tid == TypeId::of::<&'static String>() {
            let string_ref: &String = unsafe { *(&id_number as *const T).cast::<&String>() };
            return Self::is_valid_id_bytes(string_ref.as_bytes());
        }
        if size_of::<T>() == size_of::<String>() && tid == TypeId::of::<String>() {
            let owned_ref: &String = unsafe { &*(&id_number as *const T).cast::<String>() };
            return Self::is_valid_id_bytes(owned_ref.as_bytes());
        }
        if size_of::<T>() == size_of::<Cow<'static, str>>()
            && tid == TypeId::of::<Cow<'static, str>>()
        {
            let cow_ref: &Cow<'_, str> =
                unsafe { &*(&id_number as *const T).cast::<Cow<'_, str>>() };
            return Self::is_valid_id_bytes(cow_ref.as_bytes());
        }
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
