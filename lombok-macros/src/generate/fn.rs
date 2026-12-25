use super::*;

/// Builds an identifier by concatenating a constant prefix with an existing
/// identifier using a stack buffer for common identifier lengths, reusing the
/// span of that identifier so hygiene is preserved.
///
/// # Arguments
///
/// - `&str` - The constant prefix to prepend.
/// - `&Ident` - The identifier whose text is appended and whose span is inherited.
///
/// # Returns
///
/// - `Ident` - The prefixed identifier.
#[inline(always)]
fn prefixed_ident_from(prefix: &str, suffix: &Ident) -> Ident {
    let mut buf: StackFmtBuf = StackFmtBuf::new();
    let _: fmt::Result = write!(&mut buf, "{prefix}{suffix}");
    if let Some(name) = buf.as_str() {
        return Ident::new(name, suffix.span());
    }
    let name: String = format!("{prefix}{suffix}");
    Ident::new(&name, suffix.span())
}

/// Builds an identifier by concatenating a constant prefix with a plain string
/// using a stack buffer to avoid heap allocation for typical field names.
///
/// # Arguments
///
/// - `&str` - The constant prefix to prepend.
/// - `&str` - The suffix text to append.
///
/// # Returns
///
/// - `Ident` - The prefixed identifier, with a call-site span.
#[inline(always)]
fn prefixed_ident_from_str(prefix: &str, suffix: &str) -> Ident {
    let prefix_bytes: &[u8] = prefix.as_bytes();
    let suffix_bytes: &[u8] = suffix.as_bytes();
    let total_len: usize = prefix_bytes.len() + suffix_bytes.len();
    if total_len <= 128 {
        let mut buf: [u8; 128] = [0u8; 128];
        buf[..prefix_bytes.len()].copy_from_slice(prefix_bytes);
        buf[prefix_bytes.len()..total_len].copy_from_slice(suffix_bytes);
        let name: &str = unsafe { from_utf8_unchecked(&buf[..total_len]) };
        return Ident::new(name, Span::call_site());
    }
    let mut name: String = String::with_capacity(total_len);
    name.push_str(prefix);
    name.push_str(suffix);
    Ident::new(&name, Span::call_site())
}

/// Builds an identifier by concatenating a constant prefix with a tuple index
/// using a stack buffer to avoid intermediate `String` allocations.
///
/// # Arguments
///
/// - `&str` - The constant prefix to prepend.
/// - `usize` - The tuple field index rendered as the suffix.
///
/// # Returns
///
/// - `Ident` - The prefixed identifier, with a call-site span.
#[inline(always)]
fn prefixed_ident_from_index(prefix: &str, mut index: usize) -> Ident {
    let mut digits: [u8; 20] = [0u8; 20];
    let mut pos: usize = 20;
    loop {
        pos -= 1;
        digits[pos] = ASCII_ZERO + (index % 10) as u8;
        index /= 10;
        if index == 0 {
            break;
        }
    }
    let digit_slice: &[u8] = &digits[pos..];
    let prefix_bytes: &[u8] = prefix.as_bytes();
    let total_len: usize = prefix_bytes.len() + digit_slice.len();
    let mut buf: [u8; 32] = [0u8; 32];
    buf[..prefix_bytes.len()].copy_from_slice(prefix_bytes);
    buf[prefix_bytes.len()..total_len].copy_from_slice(digit_slice);
    let name: &str = unsafe { from_utf8_unchecked(&buf[..total_len]) };
    Ident::new(name, Span::call_site())
}

/// Returns the identifier of a named struct or enum field.
///
/// # Arguments
///
/// - `&Field` - Named field whose identifier is extracted.
///
/// # Returns
///
/// - `&Ident` - Reference to the field identifier.
#[inline(always)]
fn named_field_ident(field: &Field) -> &Ident {
    field.ident.as_ref().expect(FIELD_SHOULD_HAVE_A_NAME)
}

/// Strips the `"r#"` prefix from a raw identifier name slice without allocating.
///
/// # Arguments
///
/// - `&str` - The raw or plain identifier string.
///
/// # Returns
///
/// - `&str` - The cleaned identifier name slice.
#[inline(always)]
fn clean_attr_name(attr_str: &str) -> &str {
    attr_str.strip_prefix(RAW_IDENT_PREFIX).unwrap_or(attr_str)
}

/// Returns the final path segment of a `Type::Path`, if any.
///
/// # Arguments
///
/// - `&Type` - The type to inspect.
///
/// # Returns
///
/// - `Option<&PathSegment>` - The last path segment if `ty` is a `Type::Path`.
#[inline(always)]
fn last_type_segment(ty: &Type) -> Option<&PathSegment> {
    if let Type::Path(type_path) = ty {
        type_path.path.segments.last()
    } else {
        None
    }
}

/// Extracts the first generic type argument from a `PathSegment` (e.g. `Option<T>`, `Box<T>`).
///
/// # Arguments
///
/// - `&PathSegment` - The parameterized path segment to inspect.
///
/// # Returns
///
/// - `Option<&Type>` - Borrowed reference to the first type argument, if present.
#[inline(always)]
fn first_angle_type_arg(segment: &PathSegment) -> Option<&Type> {
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    match args.args.first() {
        Some(GenericArgument::Type(inner_ty)) => Some(inner_ty),
        _ => None,
    }
}

/// Extracts the success and error types from a `Result<T, E>` path segment without cloning.
///
/// # Arguments
///
/// - `&PathSegment` - The `Result` path segment.
///
/// # Returns
///
/// - `Option<(&Type, &Type)>` - Some containing `(T, E)`, or None if extraction fails.
#[inline(always)]
fn extract_result_types(segment: &PathSegment) -> Option<(&Type, &Type)> {
    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return None;
    };
    let mut ok_ty: Option<&Type> = None;
    for arg in &args.args {
        if let GenericArgument::Type(inner_ty) = arg {
            if let Some(first_ty) = ok_ty {
                return Some((first_ty, inner_ty));
            }
            ok_ty = Some(inner_ty);
        }
    }
    None
}

/// Emits a setter method directly into `out` in a single `quote!` expansion without
/// building intermediate parameter or assignment token streams.
///
/// # Arguments
///
/// - `&mut proc_macro2::TokenStream` - Destination method token stream.
/// - `Visibility` - Visibility modifier for the generated setter.
/// - `&Ident` - Generated setter method name.
/// - `&Type` - Pre-normalized field type.
/// - `Option<&proc_macro2::TokenStream>` - Optional custom parameter type override.
/// - `&F` - Field access tokens (`Ident` or tuple `Index`).
#[inline(always)]
fn emit_setter_method<F>(
    out: &mut proc_macro2::TokenStream,
    vis: Visibility,
    set_name: &Ident,
    normalized_ty: &Type,
    param_type_override: Option<&proc_macro2::TokenStream>,
    field_access: &F,
) where
    F: ToTokens,
{
    let method: proc_macro2::TokenStream = if let Some(override_type) = param_type_override {
        match ParameterType::from_token_stream(override_type) {
            ParameterType::AsRef => quote! {
                #[inline(always)]
                #vis fn #set_name(&mut self, val: impl #override_type) -> &mut Self {
                    self.#field_access = val.as_ref().to_owned();
                    self
                }
            },
            ParameterType::Into
            | ParameterType::AsMut
            | ParameterType::Deref
            | ParameterType::Custom => quote! {
                #[inline(always)]
                #vis fn #set_name(&mut self, val: impl #override_type) -> &mut Self {
                    self.#field_access = val.into();
                    self
                }
            },
            ParameterType::Direct => quote! {
                #[inline(always)]
                #vis fn #set_name(&mut self, val: #override_type) -> &mut Self {
                    self.#field_access = val;
                    self
                }
            },
        }
    } else {
        quote! {
            #[inline(always)]
            #vis fn #set_name(&mut self, val: #normalized_ty) -> &mut Self {
                self.#field_access = val;
                self
            }
        }
    };
    out.extend(method);
}

/// Checks without allocation whether `ty` contains any bare trait object requiring `+ 'static` pinning.
///
/// # Arguments
///
/// - `&Type` - The type AST node to scan.
/// - `bool` - Whether the current position is inside a reference.
///
/// # Returns
///
/// - `bool` - `true` if `normalize_type_inner` would modify `ty`.
fn needs_type_normalization(ty: &Type, behind_reference: bool) -> bool {
    match ty {
        Type::TraitObject(trait_object) => {
            let has_lifetime: bool = trait_object
                .bounds
                .iter()
                .any(|bound: &TypeParamBound| matches!(bound, TypeParamBound::Lifetime(_)));
            if !behind_reference && !has_lifetime {
                return true;
            }
            for bound in &trait_object.bounds {
                if let TypeParamBound::Trait(trait_bound) = bound {
                    for segment in &trait_bound.path.segments {
                        if let PathArguments::AngleBracketed(args) = &segment.arguments
                            && angle_args_need_normalization(args)
                        {
                            return true;
                        }
                    }
                }
            }
            false
        }
        Type::Reference(reference) => needs_type_normalization(&reference.elem, true),
        Type::Ptr(ptr) => needs_type_normalization(&ptr.elem, behind_reference),
        Type::Path(type_path) => {
            for segment in &type_path.path.segments {
                if let PathArguments::AngleBracketed(args) = &segment.arguments
                    && angle_args_need_normalization(args)
                {
                    return true;
                }
            }
            false
        }
        Type::Tuple(tuple) => tuple
            .elems
            .iter()
            .any(|elem: &Type| needs_type_normalization(elem, behind_reference)),
        Type::Paren(paren) => needs_type_normalization(&paren.elem, behind_reference),
        Type::Group(group) => needs_type_normalization(&group.elem, behind_reference),
        Type::Array(array) => needs_type_normalization(&array.elem, behind_reference),
        Type::Slice(slice) => needs_type_normalization(&slice.elem, behind_reference),
        _ => false,
    }
}

/// Checks whether any generic argument inside angle brackets requires normalization.
///
/// # Arguments
///
/// - `&AngleBracketedGenericArguments` - Angle-bracketed generic arguments to scan.
///
/// # Returns
///
/// - `bool` - `true` if any nested type needs normalization.
fn angle_args_need_normalization(args: &AngleBracketedGenericArguments) -> bool {
    for arg in &args.args {
        match arg {
            GenericArgument::Type(inner_ty) if needs_type_normalization(inner_ty, false) => {
                return true;
            }
            GenericArgument::AssocType(assoc_type)
                if needs_type_normalization(&assoc_type.ty, false) =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Returns a borrowed reference to `ty` when no bare trait objects need pinning,
/// or an owned normalized copy when `+ 'static` pinning is required.
///
/// # Arguments
///
/// - `&Type` - The field type to normalize.
///
/// # Returns
///
/// - `Cow<'_, Type>` - Borrowed original type on the fast path, or owned normalized type.
#[inline(always)]
fn normalize_signature_type_cow(ty: &Type) -> Cow<'_, Type> {
    if !needs_type_normalization(ty, false) {
        Cow::Borrowed(ty)
    } else {
        Cow::Owned(normalize_type_inner(ty, false))
    }
}

/// Recursive worker for [`normalize_signature_type_cow`].
///
/// # Arguments
///
/// - `&Type` - The type to normalize.
/// - `bool` - Whether the position is inside a reference.
///
/// # Returns
///
/// - `Type` - The normalized type.
fn normalize_type_inner(ty: &Type, behind_reference: bool) -> Type {
    match ty {
        Type::TraitObject(trait_object) => {
            let mut trait_object: TypeTraitObject = trait_object.clone();
            let has_lifetime: bool = trait_object
                .bounds
                .iter()
                .any(|bound: &TypeParamBound| matches!(bound, TypeParamBound::Lifetime(_)));
            let pin_static: bool = !behind_reference && !has_lifetime;
            if pin_static {
                trait_object.bounds.push(parse_quote!('static));
            }
            for bound in trait_object.bounds.iter_mut() {
                if let TypeParamBound::Trait(trait_bound) = bound {
                    for segment in trait_bound.path.segments.iter_mut() {
                        if let PathArguments::AngleBracketed(args) = &mut segment.arguments {
                            normalize_angle_bracketed_args(args);
                        }
                    }
                }
            }
            if pin_static {
                Type::Paren(TypeParen {
                    attrs: Vec::new(),
                    paren_token: Default::default(),
                    elem: Box::new(Type::TraitObject(trait_object)),
                })
            } else {
                Type::TraitObject(trait_object)
            }
        }
        Type::Reference(reference) => {
            let mut reference: TypeReference = reference.clone();
            reference.elem = Box::new(normalize_type_inner(&reference.elem, true));
            Type::Reference(reference)
        }
        Type::Ptr(ptr) => {
            let mut ptr: TypePtr = ptr.clone();
            ptr.elem = Box::new(normalize_type_inner(&ptr.elem, behind_reference));
            Type::Ptr(ptr)
        }
        Type::Path(type_path) => {
            let mut type_path: TypePath = type_path.clone();
            for segment in type_path.path.segments.iter_mut() {
                if let PathArguments::AngleBracketed(args) = &mut segment.arguments {
                    normalize_angle_bracketed_args(args);
                }
            }
            Type::Path(type_path)
        }
        Type::Tuple(tuple) => {
            let mut tuple: TypeTuple = tuple.clone();
            for elem in tuple.elems.iter_mut() {
                *elem = normalize_type_inner(elem, behind_reference);
            }
            Type::Tuple(tuple)
        }
        Type::Paren(paren) => {
            let mut paren: TypeParen = paren.clone();
            paren.elem = Box::new(normalize_type_inner(&paren.elem, behind_reference));
            Type::Paren(paren)
        }
        Type::Group(group) => {
            let mut group: TypeGroup = group.clone();
            group.elem = Box::new(normalize_type_inner(&group.elem, behind_reference));
            Type::Group(group)
        }
        Type::Array(array) => {
            let mut array: TypeArray = array.clone();
            array.elem = Box::new(normalize_type_inner(&array.elem, behind_reference));
            Type::Array(array)
        }
        Type::Slice(slice) => {
            let mut slice: TypeSlice = slice.clone();
            slice.elem = Box::new(normalize_type_inner(&slice.elem, behind_reference));
            Type::Slice(slice)
        }
        _ => ty.clone(),
    }
}

/// Normalizes every type argument inside angle brackets, including
/// associated type bindings such as `Iterator<Item = *mut dyn FnMut()>`.
///
/// # Arguments
///
/// - `&mut AngleBracketedGenericArguments` - The angle bracketed arguments to normalize in place.
fn normalize_angle_bracketed_args(args: &mut AngleBracketedGenericArguments) {
    for arg in args.args.iter_mut() {
        match arg {
            GenericArgument::Type(inner_ty) => {
                *inner_ty = normalize_type_inner(inner_ty, false);
            }
            GenericArgument::AssocType(assoc_type) => {
                assoc_type.ty = normalize_type_inner(&assoc_type.ty, false);
            }
            _ => {}
        }
    }
}

/// Resolves the inner target type for a dereferenced getter without allocating a `TokenStream`.
///
/// # Arguments
///
/// - `&'a Type` - Pre-normalized field type.
/// - `Option<&'a PathSegment>` - Final path segment of `normalized_ty`, if any.
/// - `bool` - Whether `normalized_ty` is `Option<T>`.
/// - `bool` - Whether `normalized_ty` is `Result<T, E>`.
///
/// # Returns
///
/// - `&'a Type` - Inner unwrapped type if applicable, otherwise `normalized_ty`.
#[inline(always)]
fn deref_return_type<'a>(
    normalized_ty: &'a Type,
    last_seg: Option<&'a PathSegment>,
    is_opt: bool,
    is_res: bool,
) -> &'a Type {
    if let Some(seg) = last_seg
        && (is_opt
            || is_res
            || seg.ident == ARC_TYPE
            || seg.ident == RC_TYPE
            || seg.ident == BOX_TYPE)
        && let Some(ty) = first_angle_type_arg(seg)
    {
        return ty;
    }
    normalized_ty
}

/// Emits getter and optional try-getter methods for a named struct field.
///
/// # Arguments
///
/// - `&mut proc_macro2::TokenStream` - Destination method token stream.
/// - `Visibility` - Visibility modifier for the generated methods.
/// - `&Ident` - Generated getter method name.
/// - `&Ident` - Field identifier.
/// - `&Type` - Pre-normalized field type.
/// - `ReturnType` - Return strategy for the getter.
#[inline(always)]
fn emit_named_get_methods(
    out: &mut proc_macro2::TokenStream,
    vis: Visibility,
    get_name: &Ident,
    attr_name_ident: &Ident,
    normalized_ty: &Type,
    return_type: ReturnType,
) {
    let last_seg: Option<&PathSegment> = last_type_segment(normalized_ty);
    let is_opt: bool = last_seg.is_some_and(|seg: &PathSegment| seg.ident == OPTION_TYPE);
    let is_res: bool =
        !is_opt && last_seg.is_some_and(|seg: &PathSegment| seg.ident == RESULT_TYPE);
    let getter_tokens: proc_macro2::TokenStream = match return_type {
        ReturnType::Reference => {
            if is_opt || is_res {
                let return_ty: &Type = last_seg
                    .and_then(first_angle_type_arg)
                    .unwrap_or(normalized_ty);
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        self.#attr_name_ident.clone().unwrap()
                    }
                }
            } else {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> &#normalized_ty {
                        &self.#attr_name_ident
                    }
                }
            }
        }
        ReturnType::Clone => quote! {
            #[inline(always)]
            #vis fn #get_name(&self) -> #normalized_ty {
                self.#attr_name_ident.clone()
            }
        },
        ReturnType::Copy => quote! {
            #[inline(always)]
            #vis fn #get_name(&self) -> #normalized_ty {
                self.#attr_name_ident
            }
        },
        ReturnType::Deref => {
            let return_ty: &Type = deref_return_type(normalized_ty, last_seg, is_opt, is_res);
            if is_opt {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        match &self.#attr_name_ident {
                            Some(value) => *value,
                            None => panic!("Attempted to dereference None value for field '{}'", stringify!(#attr_name_ident)),
                        }
                    }
                }
            } else if is_res {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        match &self.#attr_name_ident {
                            Ok(value) => (*value).clone(),
                            Err(err) => panic!("Failed to dereference Result for field '{}': {:?}", stringify!(#attr_name_ident), err),
                        }
                    }
                }
            } else if last_seg.is_some_and(|seg: &PathSegment| seg.ident == BOX_TYPE) {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        *self.#attr_name_ident
                    }
                }
            } else if last_seg
                .is_some_and(|seg: &PathSegment| seg.ident == RC_TYPE || seg.ident == ARC_TYPE)
            {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        ::std::clone::Clone::clone(&*self.#attr_name_ident)
                    }
                }
            } else {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        *self.#attr_name_ident
                    }
                }
            }
        }
    };
    out.extend(getter_tokens);
    if !is_opt && !is_res {
        return;
    }
    let try_get_name: Ident = prefixed_ident_from(TRY_GET_METHOD_PREFIX, get_name);
    let try_tokens: proc_macro2::TokenStream = match return_type {
        ReturnType::Reference => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> &#normalized_ty {
                &self.#attr_name_ident
            }
        },
        ReturnType::Clone => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> #normalized_ty {
                self.#attr_name_ident.clone()
            }
        },
        ReturnType::Copy => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> #normalized_ty {
                self.#attr_name_ident
            }
        },
        ReturnType::Deref => {
            if is_opt && let Some(inner_ty) = last_seg.and_then(first_angle_type_arg) {
                quote! {
                    #[inline(always)]
                    #vis fn #try_get_name(&self) -> Option<&(#inner_ty)> {
                        match &self.#attr_name_ident {
                            Some(value) => Some(value),
                            None => None,
                        }
                    }
                }
            } else if is_res && let Some((ok_ty, err_ty)) = last_seg.and_then(extract_result_types)
            {
                quote! {
                    #[inline(always)]
                    #vis fn #try_get_name(&self) -> Result<&(#ok_ty), &#err_ty> {
                        match &self.#attr_name_ident {
                            Ok(value) => Ok(value),
                            Err(err) => Err(err),
                        }
                    }
                }
            } else {
                proc_macro2::TokenStream::new()
            }
        }
    };
    out.extend(try_tokens);
}

/// Emits getter and optional try-getter methods for a tuple struct field.
///
/// # Arguments
///
/// - `&mut proc_macro2::TokenStream` - Destination method token stream.
/// - `Visibility` - Visibility modifier for the generated methods.
/// - `&Ident` - Generated getter method name.
/// - `&Index` - Tuple field index.
/// - `&Type` - Pre-normalized field type.
/// - `ReturnType` - Return strategy for the getter.
#[inline(always)]
fn emit_tuple_get_methods(
    out: &mut proc_macro2::TokenStream,
    vis: Visibility,
    get_name: &Ident,
    field_index: &Index,
    normalized_ty: &Type,
    return_type: ReturnType,
) {
    let last_seg: Option<&PathSegment> = last_type_segment(normalized_ty);
    let is_opt: bool = last_seg.is_some_and(|seg: &PathSegment| seg.ident == OPTION_TYPE);
    let is_res: bool =
        !is_opt && last_seg.is_some_and(|seg: &PathSegment| seg.ident == RESULT_TYPE);
    let getter_tokens: proc_macro2::TokenStream = match return_type {
        ReturnType::Reference => {
            if is_opt || is_res {
                let return_ty: &Type = last_seg
                    .and_then(first_angle_type_arg)
                    .unwrap_or(normalized_ty);
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        self.#field_index.clone().unwrap()
                    }
                }
            } else {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> &#normalized_ty {
                        &self.#field_index
                    }
                }
            }
        }
        ReturnType::Clone => quote! {
            #[inline(always)]
            #vis fn #get_name(&self) -> #normalized_ty {
                self.#field_index.clone()
            }
        },
        ReturnType::Copy => quote! {
            #[inline(always)]
            #vis fn #get_name(&self) -> #normalized_ty {
                self.#field_index
            }
        },
        ReturnType::Deref => {
            let return_ty: &Type = deref_return_type(normalized_ty, last_seg, is_opt, is_res);
            if is_opt {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        match &self.#field_index {
                            Some(value) => *value,
                            None => panic!("Cannot dereference None value"),
                        }
                    }
                }
            } else if is_res {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        match &self.#field_index {
                            Ok(value) => (*value).clone(),
                            Err(e) => panic!("Cannot dereference Err value: {:?}", e),
                        }
                    }
                }
            } else {
                quote! {
                    #[inline(always)]
                    #vis fn #get_name(&self) -> #return_ty {
                        self.#field_index
                    }
                }
            }
        }
    };
    out.extend(getter_tokens);
    if !is_opt && !is_res {
        return;
    }
    let try_get_name: Ident = prefixed_ident_from(TRY_GET_METHOD_PREFIX, get_name);
    let try_tokens: proc_macro2::TokenStream = match return_type {
        ReturnType::Reference => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> &#normalized_ty {
                &self.#field_index
            }
        },
        ReturnType::Clone => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> #normalized_ty {
                self.#field_index.clone()
            }
        },
        ReturnType::Copy => quote! {
            #[inline(always)]
            #vis fn #try_get_name(&self) -> #normalized_ty {
                self.#field_index
            }
        },
        ReturnType::Deref => {
            if is_opt && let Some(inner_ty) = last_seg.and_then(first_angle_type_arg) {
                quote! {
                    #[inline(always)]
                    #vis fn #try_get_name(&self) -> Option<&(#inner_ty)> {
                        match &self.#field_index {
                            Some(value) => Some(value),
                            None => None,
                        }
                    }
                }
            } else if is_res && let Some((ok_ty, err_ty)) = last_seg.and_then(extract_result_types)
            {
                quote! {
                    #[inline(always)]
                    #vis fn #try_get_name(&self) -> Result<&(#ok_ty), &#err_ty> {
                        match &self.#field_index {
                            Ok(value) => Ok(value),
                            Err(err) => Err(err),
                        }
                    }
                }
            } else {
                proc_macro2::TokenStream::new()
            }
        }
    };
    out.extend(try_tokens);
}

/// Scans field attributes once into stack slots without `HashMap`, `Vec`, or `HashSet` allocations.
///
/// # Arguments
///
/// - `&[Attribute]` - Attributes attached to a struct field.
/// - `bool` - Whether getter generation is enabled.
/// - `bool` - Whether mutable getter generation is enabled.
/// - `bool` - Whether setter generation is enabled.
///
/// # Returns
///
/// - `FieldAccessorConfigs` - Skip bitmask plus the first non-skipped `get`, `get_mut`, and `set` configs.
#[inline(always)]
pub(crate) fn collect_field_accessor_configs(
    attrs: &[Attribute],
    need_getter: bool,
    need_getter_mut: bool,
    need_setter: bool,
) -> FieldAccessorConfigs {
    let mut configs: FieldAccessorConfigs = FieldAccessorConfigs::default();
    for attr in attrs {
        match &attr.meta {
            Meta::List(meta_list) => {
                let Some(attr_ident) = meta_list.path.get_ident() else {
                    continue;
                };
                let func_type: FuncType = FuncType::from_ident(attr_ident);
                match func_type {
                    FuncType::Get if need_getter => {
                        let config: Config =
                            analyze_known_attr(FuncType::Get, meta_list.tokens.clone());
                        configs.skip_flags.union_with(config.skip_flags);
                        if !config.skip_flags.contains(FuncType::Get) && configs.get_cfg.is_none() {
                            configs.get_cfg = Some((config.visibility, config.return_type));
                        }
                    }
                    FuncType::GetMut if need_getter_mut => {
                        let config: Config =
                            analyze_known_attr(FuncType::GetMut, meta_list.tokens.clone());
                        configs.skip_flags.union_with(config.skip_flags);
                        if !config.skip_flags.contains(FuncType::GetMut)
                            && configs.get_mut_cfg.is_none()
                        {
                            configs.get_mut_cfg = Some(config.visibility);
                        }
                    }
                    FuncType::Set if need_setter => {
                        let config: Config =
                            analyze_known_attr(FuncType::Set, meta_list.tokens.clone());
                        configs.skip_flags.union_with(config.skip_flags);
                        if !config.skip_flags.contains(FuncType::Set) && configs.set_cfg.is_none() {
                            configs.set_cfg = Some((config.visibility, config.param_type_override));
                        }
                    }
                    _ => {}
                }
            }
            Meta::Path(path) => {
                let Some(attr_ident) = path.get_ident() else {
                    continue;
                };
                match FuncType::from_ident(attr_ident) {
                    FuncType::Get if need_getter && configs.get_cfg.is_none() => {
                        configs.get_cfg = Some((Visibility::Public, ReturnType::Reference));
                    }
                    FuncType::GetMut if need_getter_mut && configs.get_mut_cfg.is_none() => {
                        configs.get_mut_cfg = Some(Visibility::Public);
                    }
                    FuncType::Set if need_setter && configs.set_cfg.is_none() => {
                        configs.set_cfg = Some((Visibility::Public, None));
                    }
                    _ => {}
                }
            }
            Meta::NameValue(_) => {}
        }
    }
    configs
}

/// Generates getter and setter functions for a named struct field directly into `out`.
///
/// # Arguments
///
/// - `&mut proc_macro2::TokenStream` - Destination method token stream.
/// - `&Field` - The field structure to generate for.
/// - `bool` - Whether to generate a getter function.
/// - `bool` - Whether to generate a mutable getter function.
/// - `bool` - Whether to generate a setter function.
fn emit_named_getter_setter(
    out: &mut proc_macro2::TokenStream,
    field: &Field,
    need_getter: bool,
    need_getter_mut: bool,
    need_setter: bool,
) {
    let configs: FieldAccessorConfigs =
        collect_field_accessor_configs(&field.attrs, need_getter, need_getter_mut, need_setter);
    let do_get: bool = need_getter && !configs.skip_flags.contains(FuncType::Get);
    let do_get_mut: bool = need_getter_mut && !configs.skip_flags.contains(FuncType::GetMut);
    let do_set: bool = need_setter && !configs.skip_flags.contains(FuncType::Set);
    if !do_get && !do_get_mut && !do_set {
        return;
    }
    let attr_name_ident: &Ident = named_field_ident(field);
    let mut name_buf: StackFmtBuf = StackFmtBuf::new();
    let _: fmt::Result = write!(&mut name_buf, "{attr_name_ident}");
    let owned_name: String;
    let attr_name_str: &str = if let Some(s) = name_buf.as_str() {
        s
    } else {
        owned_name = attr_name_ident.to_string();
        owned_name.as_str()
    };
    let clean_name: &str = clean_attr_name(attr_name_str);
    let normalized_ty: Cow<'_, Type> = normalize_signature_type_cow(&field.ty);
    if do_get {
        let (vis, ret_ty): (Visibility, ReturnType) = configs
            .get_cfg
            .unwrap_or((Visibility::Public, ReturnType::Reference));
        let get_name: Ident = prefixed_ident_from_str(GET_METHOD_PREFIX, clean_name);
        emit_named_get_methods(out, vis, &get_name, attr_name_ident, &normalized_ty, ret_ty);
    }
    if do_get_mut {
        let vis: Visibility = configs.get_mut_cfg.unwrap_or(Visibility::Public);
        let get_mut_name: Ident = prefixed_ident_from_str(GET_MUT_METHOD_PREFIX, clean_name);
        let ty_ref: &Type = normalized_ty.as_ref();
        out.extend(quote! {
            #[inline(always)]
            #vis fn #get_mut_name(&mut self) -> &mut #ty_ref {
                &mut self.#attr_name_ident
            }
        });
    }
    if do_set {
        let (vis, override_opt): (Visibility, Option<proc_macro2::TokenStream>) =
            configs.set_cfg.unwrap_or((Visibility::Public, None));
        let set_name: Ident = prefixed_ident_from_str(SET_METHOD_PREFIX, clean_name);
        emit_setter_method(
            out,
            vis,
            &set_name,
            &normalized_ty,
            override_opt.as_ref(),
            attr_name_ident,
        );
    }
}

/// Generates getter and setter functions for a tuple struct field directly into `out`.
///
/// # Arguments
///
/// - `&mut proc_macro2::TokenStream` - Destination method token stream.
/// - `&Field` - The field structure to generate for.
/// - `usize` - The index of the field in the tuple struct.
/// - `bool` - Whether to generate a getter function.
/// - `bool` - Whether to generate a mutable getter function.
/// - `bool` - Whether to generate a setter function.
fn emit_tuple_getter_setter(
    out: &mut proc_macro2::TokenStream,
    field: &Field,
    index: usize,
    need_getter: bool,
    need_getter_mut: bool,
    need_setter: bool,
) {
    let configs: FieldAccessorConfigs =
        collect_field_accessor_configs(&field.attrs, need_getter, need_getter_mut, need_setter);
    let do_get: bool = need_getter && !configs.skip_flags.contains(FuncType::Get);
    let do_get_mut: bool = need_getter_mut && !configs.skip_flags.contains(FuncType::GetMut);
    let do_set: bool = need_setter && !configs.skip_flags.contains(FuncType::Set);
    if !do_get && !do_get_mut && !do_set {
        return;
    }
    let field_index: Index = Index::from(index);
    let normalized_ty: Cow<'_, Type> = normalize_signature_type_cow(&field.ty);
    if do_get {
        let (vis, ret_ty): (Visibility, ReturnType) = configs
            .get_cfg
            .unwrap_or((Visibility::Public, ReturnType::Reference));
        let get_name: Ident = prefixed_ident_from_index(GET_METHOD_PREFIX, index);
        emit_tuple_get_methods(out, vis, &get_name, &field_index, &normalized_ty, ret_ty);
    }
    if do_get_mut {
        let vis: Visibility = configs.get_mut_cfg.unwrap_or(Visibility::Public);
        let get_mut_name: Ident = prefixed_ident_from_index(GET_MUT_METHOD_PREFIX, index);
        let ty_ref: &Type = normalized_ty.as_ref();
        out.extend(quote! {
            #[inline(always)]
            #vis fn #get_mut_name(&mut self) -> &mut #ty_ref {
                &mut self.#field_index
            }
        });
    }
    if do_set {
        let (vis, override_opt): (Visibility, Option<proc_macro2::TokenStream>) =
            configs.set_cfg.unwrap_or((Visibility::Public, None));
        let set_name: Ident = prefixed_ident_from_index(SET_METHOD_PREFIX, index);
        emit_setter_method(
            out,
            vis,
            &set_name,
            &normalized_ty,
            override_opt.as_ref(),
            &field_index,
        );
    }
}

/// Expands `Lombok`-style accessor methods for a parsed [`DeriveInput`].
///
/// # Arguments
///
/// - `&DeriveInput` - Parsed derive input item.
/// - `bool` - Whether to generate getter functions.
/// - `bool` - Whether to generate mutable getter functions.
/// - `bool` - Whether to generate setter functions.
///
/// # Returns
///
/// - `proc_macro2::TokenStream` - Generated `impl` block token stream.
pub(crate) fn expand_lombok_data(
    input: &DeriveInput,
    need_getter: bool,
    need_getter_mut: bool,
    need_setter: bool,
) -> proc_macro2::TokenStream {
    let name: &Ident = &input.ident;
    let (impl_generics, ty_generics, where_clause): (
        ImplGenerics<'_>,
        TypeGenerics<'_>,
        Option<&WhereClause>,
    ) = input.generics.split_for_impl();
    let mut methods: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
    match &input.data {
        Data::Struct(s) => match &s.fields {
            Fields::Named(named) => {
                for field in &named.named {
                    emit_named_getter_setter(
                        &mut methods,
                        field,
                        need_getter,
                        need_getter_mut,
                        need_setter,
                    );
                }
            }
            Fields::Unnamed(unnamed) => {
                for (index, field) in unnamed.unnamed.iter().enumerate() {
                    emit_tuple_getter_setter(
                        &mut methods,
                        field,
                        index,
                        need_getter,
                        need_getter_mut,
                        need_setter,
                    );
                }
            }
            Fields::Unit => {}
        },
        _ => panic!("{}", UNSUPPORTED_DATA_DERIVE),
    }
    quote! {
    /// Implements `impl #impl_generics #name #ty_generics #where_clause`.
            impl #impl_generics #name #ty_generics #where_clause {
                #methods
            }
        }
}

/// Processes the input token stream to generate `Lombok`-style boilerplate code.
///
/// # Arguments
///
/// - `TokenStream` - The input tokens to be processed.
/// - `bool` - Whether to generate getter functions.
/// - `bool` - Whether to generate mutable getter functions.
/// - `bool` - Whether to generate setter functions.
///
/// # Returns
///
/// - `TokenStream` - The transformed tokens with `Lombok`-style data code.
pub(crate) fn inner_lombok_data(
    input: TokenStream,
    need_getter: bool,
    need_getter_mut: bool,
    need_setter: bool,
) -> TokenStream {
    let input: DeriveInput = parse_macro_input!(input as DeriveInput);
    expand_lombok_data(&input, need_getter, need_getter_mut, need_setter).into()
}

/// Implements the `std::fmt::Display` trait for a given struct or enum.
///
/// # Arguments
///
/// - `TokenStream` - The input token stream to parse.
/// - `bool` - Whether to use detailed debug format.
///
/// # Returns
///
/// - `TokenStream` - The generated `Display` implementation.
pub(super) fn inner_display(input: TokenStream, is_format: bool) -> TokenStream {
    let header: ItemHeader = parse_macro_input!(input as ItemHeader);
    let name: &Ident = &header.ident;
    let generics: &Generics = &header.generics;
    let (impl_generics, ty_generics, where_clause): (
        ImplGenerics<'_>,
        TypeGenerics<'_>,
        Option<&WhereClause>,
    ) = generics.split_for_impl();
    let expanded: proc_macro2::TokenStream = if is_format {
        quote! {
        /// Implements `impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause`.
                    impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause {
        /// Formats the [`Self`] via the supplied formatter.
        ///
        /// # Arguments
        ///
        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
        ///
        /// # Returns
        ///
        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                        #[inline(always)]
                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                            write!(f, "{0:#?}", self)
                        }
                    }
                }
    } else {
        quote! {
        /// Implements `impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause`.
                    impl #impl_generics ::std::fmt::Display for #name #ty_generics #where_clause {
        /// Formats the [`Self`] via the supplied formatter.
        ///
        /// # Arguments
        ///
        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
        ///
        /// # Returns
        ///
        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                        #[inline(always)]
                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                            if !f.alternate() && f.width().is_none() && f.precision().is_none() {
                                return ::std::fmt::Debug::fmt(self, f);
                            }
                            write!(f, "{:?}", self)
                        }
                    }
                }
    };
    TokenStream::from(expanded)
}

/// Generates `Display` implementation with standard debug format.
///
/// # Arguments
///
/// - `TokenStream` - The input token stream to parse.
///
/// # Returns
///
/// - `TokenStream` - The generated `Display` implementation.
#[inline(always)]
pub(crate) fn inner_display_debug(input: TokenStream) -> TokenStream {
    inner_display(input, false)
}

/// Generates `Display` implementation with detailed debug format.
///
/// # Arguments
///
/// - `TokenStream` - The input token stream to parse.
///
/// # Returns
///
/// - `TokenStream` - The generated `Display` implementation.
#[inline(always)]
pub(crate) fn inner_display_debug_format(input: TokenStream) -> TokenStream {
    inner_display(input, true)
}

/// Checks whether a field carries `#[debug(skip)]` without heap allocation.
///
/// # Arguments
///
/// - `&Field` - The field whose attributes are checked.
///
/// # Returns
///
/// - `bool` - `true` if `#[debug(skip)]` is present.
#[inline(always)]
fn should_skip_field_for_debug(field: &Field) -> bool {
    for attr in &field.attrs {
        if let Meta::List(meta_list) = &attr.meta
            && meta_list.path.is_ident(DEBUG)
            && tokens_contain_skip(&meta_list.tokens)
        {
            return true;
        }
    }
    false
}

/// Returns local stack-buffered formatting definitions used by the non-alternate `CustomDebug` fast path.
///
/// # Returns
///
/// - `proc_macro2::TokenStream` - Local buffer and autoref specialization helper definitions.
#[inline(always)]
fn custom_debug_fast_prelude() -> proc_macro2::TokenStream {
    quote! {
            struct __LombokBuf<'__a, '__b> {
                f: &'__a mut ::std::fmt::Formatter<'__b>,
                buf: [::std::mem::MaybeUninit<u8>; 256],
                len: usize,
            }
            trait __LombokBufOps {
                /// Flushes buffered bytes into the underlying formatter.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Result of flushing buffered bytes.
                fn flush(&mut self) -> ::std::fmt::Result;
                /// Appends a UTF-8 string slice into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&str` - String slice to append.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                fn push_str(&mut self, s: &str) -> ::std::fmt::Result;
                /// Formats a string slice with Debug quotes using the fast ASCII path when possible.
                ///
                /// # Arguments
                ///
                /// - `&str` - String slice to quote and append.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                fn push_quoted_str(&mut self, s: &str) -> ::std::fmt::Result;
            }
    /// Implements [`__LombokBufOps`] for [`__LombokBuf`].
            impl __LombokBufOps for __LombokBuf<'_, '_> {
                /// Flushes buffered bytes into the underlying formatter.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Result of flushing buffered bytes.
                #[inline(always)]
                fn flush(&mut self) -> ::std::fmt::Result {
                    let Self { f, buf, len } = self;
                    if *len != 0 {
                        let cur_len: usize = *len;
                        *len = 0;
                        let s: &str = unsafe {
                            ::std::str::from_utf8_unchecked(::std::slice::from_raw_parts(
                                buf.as_ptr().cast::<u8>(),
                                cur_len,
                            ))
                        };
                        f.write_str(s)?;
                    }
                    ::std::result::Result::Ok(())
                }
                /// Appends a UTF-8 string slice into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&str` - String slice to append.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn push_str(&mut self, s: &str) -> ::std::fmt::Result {
                    let bytes: &[u8] = s.as_bytes();
                    let n: usize = bytes.len();
                    let Self { f, buf, len } = self;
                    if *len + n <= 256 {
                        unsafe {
                            ::std::ptr::copy_nonoverlapping(
                                bytes.as_ptr(),
                                buf.as_mut_ptr().cast::<u8>().add(*len),
                                n,
                            );
                        }
                        *len += n;
                        return ::std::result::Result::Ok(());
                    }
                    if *len != 0 {
                        let cur_len: usize = *len;
                        *len = 0;
                        let flushed: &str = unsafe {
                            ::std::str::from_utf8_unchecked(::std::slice::from_raw_parts(
                                buf.as_ptr().cast::<u8>(),
                                cur_len,
                            ))
                        };
                        f.write_str(flushed)?;
                    }
                    if n <= 256 {
                        unsafe {
                            ::std::ptr::copy_nonoverlapping(
                                bytes.as_ptr(),
                                buf.as_mut_ptr().cast::<u8>(),
                                n,
                            );
                        }
                        *len = n;
                        return ::std::result::Result::Ok(());
                    }
                    f.write_str(s)
                }
                /// Formats a string slice with Debug quotes using the fast ASCII path when possible.
                ///
                /// # Arguments
                ///
                /// - `&str` - String slice to quote and append.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn push_quoted_str(&mut self, s: &str) -> ::std::fmt::Result {
                    let bytes: &[u8] = s.as_bytes();
                    let n: usize = bytes.len();
                    let mut all_plain: bool = true;
                    let mut idx: usize = 0;
                    const HI: u64 = 0x8080_8080_8080_8080;
                    const ONES: u64 = 0x0101_0101_0101_0101;
                    while idx + 8 <= n {
                        let word: u64 = ::std::primitive::u64::from_ne_bytes(unsafe {
                            ::std::ptr::read_unaligned(bytes.as_ptr().add(idx).cast::<[u8; 8]>())
                        });
                        let lt20: u64 = (((word | HI) - 0x2020_2020_2020_2020) & HI) ^ HI;
                        let ge7f: u64 = (word | ((word & !HI) + ONES)) & HI;
                        let q: u64 = word ^ 0x2222_2222_2222_2222;
                        let has_q: u64 = q.wrapping_sub(ONES) & !q & HI;
                        let sl: u64 = word ^ 0x5C5C_5C5C_5C5C_5C5C;
                        let has_sl: u64 = sl.wrapping_sub(ONES) & !sl & HI;
                        let bad_lo: u64 = lt20 | ge7f;
                        let bad_hi: u64 = has_q | has_sl;
                        if (bad_lo | bad_hi) != 0 {
                            all_plain = false;
                            break;
                        }
                        idx += 8;
                    }
                    if all_plain {
                        while idx < n {
                            let b: u8 = bytes[idx];
                            if b.wrapping_sub(0x20) > 0x5E || b == b'"' || b == b'\\' {
                                all_plain = false;
                                break;
                            }
                            idx += 1;
                        }
                    }
                    if all_plain {
                        let Self { buf, len, .. } = self;
                        if *len + n + 2 <= 256 {
                            unsafe {
                                let dst: *mut u8 = buf.as_mut_ptr().cast::<u8>().add(*len);
                                *dst = b'"';
                                ::std::ptr::copy_nonoverlapping(bytes.as_ptr(), dst.add(1), n);
                                *dst.add(n + 1) = b'"';
                            }
                            *len += n + 2;
                            return ::std::result::Result::Ok(());
                        }
                        self.push_str("\"")?;
                        self.push_str(s)?;
                        return self.push_str("\"");
                    }
                    self.flush()?;
                    let Self { f, .. } = self;
                    ::std::fmt::Debug::fmt(s, f)
                }
            }
            struct __LombokWrap<'__v, __T: ?Sized>(&'__v __T);
            trait __LombokDbgSpec {
                /// Formats the wrapped field value into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result;
            }
            trait __LombokDbgFallback {
                /// Formats the wrapped field value via standard `Debug::fmt`.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result;
            }
    /// Implements `impl __LombokDbgSpec for &__LombokWrap<'_, ::std::string::String>`.
            impl __LombokDbgSpec for &__LombokWrap<'_, ::std::string::String> {
                /// Formats a `String` field into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    let __LombokWrap(inner) = *self;
                    buf.push_quoted_str(inner.as_str())
                }
            }
    /// Implements `impl __LombokDbgSpec for &__LombokWrap<'_, str>`.
            impl __LombokDbgSpec for &__LombokWrap<'_, str> {
                /// Formats a `str` field into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    let __LombokWrap(inner) = *self;
                    buf.push_quoted_str(*inner)
                }
            }
    /// Implements `impl __LombokDbgSpec for &__LombokWrap<'_, &str>`.
            impl __LombokDbgSpec for &__LombokWrap<'_, &str> {
                /// Formats a `&str` field into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    let __LombokWrap(inner) = *self;
                    buf.push_quoted_str(**inner)
                }
            }
    /// Implements `impl __LombokDbgSpec for &__LombokWrap<'_, bool>`.
            impl __LombokDbgSpec for &__LombokWrap<'_, bool> {
                /// Formats a `bool` field into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    let __LombokWrap(inner) = *self;
                    buf.push_str(if **inner { #BOOL_TRUE_LIT } else { #BOOL_FALSE_LIT })
                }
            }
            impl<__T: ::std::fmt::Debug> __LombokDbgSpec for &__LombokWrap<'_, ::std::option::Option<__T>> {
                /// Formats an `Option<T>` field into the stack buffer.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    let __LombokWrap(inner) = *self;
                    match *inner {
                        ::std::option::Option::Some(__v) => {
                            buf.push_str(#SOME_OPEN_LIT)?;
                            (&&__LombokWrap(__v)).__lombok_dbg(buf)?;
                            buf.push_str(")")
                        }
                        ::std::option::Option::None => buf.push_str(#NONE_LIT),
                    }
                }
            }
            impl<__T: ::std::fmt::Debug + ?Sized> __LombokDbgFallback for __LombokWrap<'_, __T> {
                /// Formats an arbitrary `Debug` field by flushing first and delegating to `Debug::fmt`.
                ///
                /// # Arguments
                ///
                /// - `&mut __LombokBuf<'_, '_>` - Target formatting buffer.
                ///
                /// # Returns
                ///
                /// - `::std::fmt::Result` - Formatting result.
                #[inline(always)]
                fn __lombok_dbg(&self, buf: &mut __LombokBuf<'_, '_>) -> ::std::fmt::Result {
                    buf.flush()?;
                    let Self(inner) = self;
                    let __LombokBuf { f, .. } = buf;
                    ::std::fmt::Debug::fmt(*inner, f)
                }
            }
        }
}

/// Expands a custom `Debug` implementation respecting `#[debug(skip)]` for a parsed [`DeriveInput`].
///
/// # Arguments
///
/// - `&DeriveInput` - Parsed derive input item.
///
/// # Returns
///
/// - `proc_macro2::TokenStream` - Generated `Debug` implementation token stream.
pub(crate) fn expand_custom_debug(input: &DeriveInput) -> proc_macro2::TokenStream {
    let name: &Ident = &input.ident;
    let generics: &Generics = &input.generics;
    let (impl_generics, ty_generics, where_clause): (
        ImplGenerics<'_>,
        TypeGenerics<'_>,
        Option<&WhereClause>,
    ) = generics.split_for_impl();
    match &input.data {
        Data::Struct(data_struct) => {
            let struct_name_str: String = name.to_string();
            match &data_struct.fields {
                Fields::Named(named) => {
                    let mut debug_fields: proc_macro2::TokenStream =
                        proc_macro2::TokenStream::new();
                    let mut fast_writes: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                    let mut kept_count: usize = 0;
                    for field in &named.named {
                        let field_name: &Ident = named_field_ident(field);
                        if !should_skip_field_for_debug(field) {
                            let field_name_str: String = field_name.to_string();
                            debug_fields.extend(quote! {
                                .field(#field_name_str, &self.#field_name)
                            });
                            let prefix: String = if kept_count == 0 {
                                format!("{struct_name_str} {{ {field_name_str}: ")
                            } else {
                                format!(", {field_name_str}: ")
                            };
                            fast_writes.extend(quote! {
                                __lombok_buf.push_str(#prefix)?;
                                (&&__LombokWrap(&self.#field_name)).__lombok_dbg(&mut __lombok_buf)?;
                            });
                            kept_count += 1;
                        }
                    }
                    if kept_count == 0 {
                        quote! {
                        /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                                                    impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
                        /// Formats the [`Self`] via the supplied formatter.
                        ///
                        /// # Arguments
                        ///
                        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
                        ///
                        /// # Returns
                        ///
                        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                                        #[inline(always)]
                                                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                                            f.write_str(#struct_name_str)
                                                        }
                                                    }
                                                }
                    } else {
                        let fast_prelude: proc_macro2::TokenStream = custom_debug_fast_prelude();
                        quote! {
                        /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                                                    impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
                        /// Formats the [`Self`] via the supplied formatter.
                        ///
                        /// # Arguments
                        ///
                        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
                        ///
                        /// # Returns
                        ///
                        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                                        #[inline(always)]
                                                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                                            if !f.alternate() {
                                                                #fast_prelude
                                                                let mut __lombok_buf: __LombokBuf<'_, '_> = __LombokBuf {
                                                                    f,
                                                                    buf: [::std::mem::MaybeUninit::uninit(); 256],
                                                                    len: 0,
                                                                };
                                                                #fast_writes
                                                                __lombok_buf.push_str(" }")?;
                                                                return __lombok_buf.flush();
                                                            }
                                                            f.debug_struct(#struct_name_str)
                                                                #debug_fields
                                                                .finish()
                                                        }
                                                    }
                                                }
                    }
                }
                Fields::Unnamed(unnamed) => {
                    let mut debug_fields: proc_macro2::TokenStream =
                        proc_macro2::TokenStream::new();
                    let mut fast_writes: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                    let mut kept_count: usize = 0;
                    for (i, field) in unnamed.unnamed.iter().enumerate() {
                        if !should_skip_field_for_debug(field) {
                            let field_index: Index = Index::from(i);
                            debug_fields.extend(quote! {
                                .field(&self.#field_index)
                            });
                            if kept_count == 0 {
                                let open: String = format!("{struct_name_str}(");
                                fast_writes.extend(quote! {
                                    __lombok_buf.push_str(#open)?;
                                    (&&__LombokWrap(&self.#field_index)).__lombok_dbg(&mut __lombok_buf)?;
                                });
                            } else {
                                fast_writes.extend(quote! {
                                    __lombok_buf.push_str(", ")?;
                                    (&&__LombokWrap(&self.#field_index)).__lombok_dbg(&mut __lombok_buf)?;
                                });
                            }
                            kept_count += 1;
                        }
                    }
                    if kept_count == 0 {
                        quote! {
                        /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                                                    impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
                        /// Formats the [`Self`] via the supplied formatter.
                        ///
                        /// # Arguments
                        ///
                        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
                        ///
                        /// # Returns
                        ///
                        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                                        #[inline(always)]
                                                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                                            f.write_str(#struct_name_str)
                                                        }
                                                    }
                                                }
                    } else {
                        let fast_prelude: proc_macro2::TokenStream = custom_debug_fast_prelude();
                        quote! {
                        /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                                                    impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
                        /// Formats the [`Self`] via the supplied formatter.
                        ///
                        /// # Arguments
                        ///
                        /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
                        ///
                        /// # Returns
                        ///
                        /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                                        #[inline(always)]
                                                        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                                            if !f.alternate() {
                                                                #fast_prelude
                                                                let mut __lombok_buf: __LombokBuf<'_, '_> = __LombokBuf {
                                                                    f,
                                                                    buf: [::std::mem::MaybeUninit::uninit(); 256],
                                                                    len: 0,
                                                                };
                                                                #fast_writes
                                                                __lombok_buf.push_str(")")?;
                                                                return __lombok_buf.flush();
                                                            }
                                                            f.debug_tuple(#struct_name_str)
                                                                #debug_fields
                                                                .finish()
                                                        }
                                                    }
                                                }
                    }
                }
                Fields::Unit => {
                    quote! {
                    /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                                            impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
                    /// Formats the [`Self`] via the supplied formatter.
                    ///
                    /// # Arguments
                    ///
                    /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
                    ///
                    /// # Returns
                    ///
                    /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                                #[inline(always)]
                                                fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                                    f.write_str(#struct_name_str)
                                                }
                                            }
                                        }
                }
            }
        }
        Data::Enum(data_enum) => {
            let mut variants: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
            for variant in &data_enum.variants {
                let variant_name: &Ident = &variant.ident;
                let variant_name_str: String = variant_name.to_string();
                let arm: proc_macro2::TokenStream = match &variant.fields {
                    Fields::Named(fields_named) => {
                        let mut field_patterns: Vec<&Ident> =
                            Vec::with_capacity(fields_named.named.len());
                        let mut debug_fields: proc_macro2::TokenStream =
                            proc_macro2::TokenStream::new();
                        let mut fast_writes: proc_macro2::TokenStream =
                            proc_macro2::TokenStream::new();
                        let mut kept_count: usize = 0;
                        for field in &fields_named.named {
                            let field_name: &Ident = named_field_ident(field);
                            field_patterns.push(field_name);
                            if !should_skip_field_for_debug(field) {
                                let field_name_str: String = field_name.to_string();
                                debug_fields.extend(quote! {
                                    .field(#field_name_str, #field_name)
                                });
                                let prefix: String = if kept_count == 0 {
                                    format!("{variant_name_str} {{ {field_name_str}: ")
                                } else {
                                    format!(", {field_name_str}: ")
                                };
                                fast_writes.extend(quote! {
                                    f.write_str(#prefix)?;
                                    ::std::fmt::Debug::fmt(#field_name, f)?;
                                });
                                kept_count += 1;
                            }
                        }
                        if kept_count == 0 {
                            quote! {
                                #name::#variant_name { #(#field_patterns),* } => {
                                    f.write_str(#variant_name_str)
                                }
                            }
                        } else {
                            quote! {
                                #name::#variant_name { #(#field_patterns),* } => {
                                    if !f.alternate() {
                                        #fast_writes
                                        return f.write_str(" }");
                                    }
                                    f.debug_struct(#variant_name_str)
                                        #debug_fields
                                        .finish()
                                }
                            }
                        }
                    }
                    Fields::Unnamed(fields_unnamed) => {
                        let mut field_patterns: Vec<Ident> =
                            Vec::with_capacity(fields_unnamed.unnamed.len());
                        let mut debug_fields: proc_macro2::TokenStream =
                            proc_macro2::TokenStream::new();
                        let mut fast_writes: proc_macro2::TokenStream =
                            proc_macro2::TokenStream::new();
                        let mut kept_count: usize = 0;
                        for (i, field) in fields_unnamed.unnamed.iter().enumerate() {
                            let field_name: Ident = prefixed_ident_from_index(FIELD_NAME_PREFIX, i);
                            if !should_skip_field_for_debug(field) {
                                debug_fields.extend(quote! {
                                    .field(#field_name)
                                });
                                if kept_count == 0 {
                                    let open: String = format!("{variant_name_str}(");
                                    fast_writes.extend(quote! {
                                        f.write_str(#open)?;
                                        ::std::fmt::Debug::fmt(#field_name, f)?;
                                    });
                                } else {
                                    fast_writes.extend(quote! {
                                        f.write_str(", ")?;
                                        ::std::fmt::Debug::fmt(#field_name, f)?;
                                    });
                                }
                                kept_count += 1;
                            }
                            field_patterns.push(field_name);
                        }
                        if kept_count == 0 {
                            quote! {
                                #name::#variant_name(#(#field_patterns),*) => {
                                    f.write_str(#variant_name_str)
                                }
                            }
                        } else {
                            quote! {
                                #name::#variant_name(#(#field_patterns),*) => {
                                    if !f.alternate() {
                                        #fast_writes
                                        return f.write_str(")");
                                    }
                                    f.debug_tuple(#variant_name_str)
                                        #debug_fields
                                        .finish()
                                }
                            }
                        }
                    }
                    Fields::Unit => {
                        quote! {
                            #name::#variant_name => {
                                f.write_str(#variant_name_str)
                            }
                        }
                    }
                };
                variants.extend(arm);
            }
            quote! {
            /// Implements `impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause`.
                            impl #impl_generics ::std::fmt::Debug for #name #ty_generics #where_clause {
            /// Formats the [`Self`] via the supplied formatter.
            ///
            /// # Arguments
            ///
            /// - `&mut ::std::fmt::Formatter<'_>` - The formatter receiving the formatted output.
            ///
            /// # Returns
            ///
            /// - `::std::fmt::Result` - A `::std::fmt::Result` value.
                                #[inline(always)]
                                fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                                    match self {
                                        #variants
                                    }
                                }
                            }
                        }
        }
        Data::Union(_) => {
            panic!("Debug derive is not supported for unions")
        }
    }
}

/// Generates a custom Debug implementation respecting `#[debug(skip)]`.
///
/// # Arguments
///
/// - `TokenStream` - The input token stream to parse.
///
/// # Returns
///
/// - `TokenStream` - The generated `Debug` implementation.
pub(crate) fn inner_custom_debug(input: TokenStream) -> TokenStream {
    let input: DeriveInput = parse_macro_input!(input as DeriveInput);
    expand_custom_debug(&input).into()
}

/// Checks if a field should be skipped for New constructor generation without heap allocation.
///
/// # Arguments
///
/// - `&Field` - The field structure to analyze for skip attribute.
///
/// # Returns
///
/// - `bool` - True if the field should be skipped, false otherwise.
#[inline(always)]
fn should_skip_field_for_new(field: &Field) -> bool {
    for attr in &field.attrs {
        if let Meta::List(meta_list) = &attr.meta
            && meta_list.path.is_ident(NEW)
            && tokens_contain_skip(&meta_list.tokens)
        {
            return true;
        }
    }
    false
}

/// Expands a `new` constructor implementation for a parsed [`DeriveInput`].
///
/// # Arguments
///
/// - `&DeriveInput` - The derive input representing the struct.
/// - `Visibility` - The visibility for the generated constructor function.
///
/// # Returns
///
/// - `proc_macro2::TokenStream` - The generated constructor token stream.
pub(crate) fn expand_new_constructor(
    input: &DeriveInput,
    visibility: Visibility,
) -> proc_macro2::TokenStream {
    let name: &Ident = &input.ident;
    let generics: &Generics = &input.generics;
    let (impl_generics, ty_generics, where_clause): (
        ImplGenerics<'_>,
        TypeGenerics<'_>,
        Option<&WhereClause>,
    ) = generics.split_for_impl();
    let (params, constructor_fields): (proc_macro2::TokenStream, proc_macro2::TokenStream) =
        match &input.data {
            Data::Struct(data_struct) => match &data_struct.fields {
                Fields::Named(named_fields) => {
                    let mut params: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                    let mut field_initializers: proc_macro2::TokenStream =
                        proc_macro2::TokenStream::new();
                    for field in &named_fields.named {
                        let original_name: &Ident = named_field_ident(field);
                        if !should_skip_field_for_new(field) {
                            let field_type: &Type = &field.ty;
                            params.extend(quote! { #original_name: #field_type, });
                            field_initializers.extend(quote! { #original_name, });
                        } else {
                            let default_init: proc_macro2::TokenStream =
                                quote! { #original_name: Default::default() };
                            field_initializers.extend(default_init);
                            field_initializers.extend(quote! { , });
                        }
                    }
                    (params, quote! { { #field_initializers } })
                }
                Fields::Unnamed(unnamed_fields) => {
                    let mut params: proc_macro2::TokenStream = proc_macro2::TokenStream::new();
                    let mut field_initializers: proc_macro2::TokenStream =
                        proc_macro2::TokenStream::new();
                    for (index, field) in unnamed_fields.unnamed.iter().enumerate() {
                        if !should_skip_field_for_new(field) {
                            let param_name: Ident =
                                prefixed_ident_from_index(FIELD_NAME_PREFIX, index);
                            let field_type: &Type = &field.ty;
                            params.extend(quote! { #param_name: #field_type, });
                            field_initializers.extend(quote! { #param_name, });
                        } else {
                            field_initializers
                                .extend(quote! { ::std::default::Default::default(), });
                        }
                    }
                    (params, quote! { ( #field_initializers ) })
                }
                Fields::Unit => (proc_macro2::TokenStream::new(), quote! { {} }),
            },
            _ => panic!("{}", UNSUPPORTED_NEW_DERIVE),
        };
    quote! {
    /// Implements `impl #impl_generics #name #ty_generics #where_clause`.
            impl #impl_generics #name #ty_generics #where_clause {
                #[inline(always)]
                #visibility fn new(#params) -> Self {
                    Self #constructor_fields
                }
            }
        }
}

/// Generates a constructor function for a struct with the specified visibility.
///
/// # Arguments
///
/// - `&DeriveInput` - The derive input representing the struct.
/// - `Visibility` - The visibility for the generated constructor function.
///
/// # Returns
///
/// - `TokenStream` - The generated constructor implementation.
pub(crate) fn inner_new_constructor(input: &DeriveInput, visibility: Visibility) -> TokenStream {
    expand_new_constructor(input, visibility).into()
}
