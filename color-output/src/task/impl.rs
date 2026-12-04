use super::*;

/// Default implementation for Task with empty text list.
impl<'a> Default for Task<'a> {
    /// Creates an empty task with no text entries.
    ///
    /// # Returns
    ///
    /// - `Self` - An empty task.
    #[inline(always)]
    fn default() -> Self {
        Self { text_list: vec![] }
    }
}

/// Implementation of task operations.
impl<'a> Task<'a> {
    /// Adds a text configuration to the task list.
    ///
    /// # Arguments
    ///
    /// - `Text<'a>` - The text configuration to add
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The task for method chaining
    #[inline(always)]
    pub fn add(&mut self, new_text: Text<'a>) -> &mut Self {
        self.get_mut_text_list().push(new_text);
        self
    }

    /// Runs all tasks in the list.
    ///
    /// # Returns
    ///
    /// - `&mut Self` - The task instance after execution.
    pub fn run_all(&mut self) -> &mut Self {
        OUTPUT_SCRATCH.with(|cell: &RefCell<String>| {
            let mut output_str: RefMut<'_, String> = cell.borrow_mut();
            output_str.clear();
            for text in self.get_text_list().iter() {
                text.write_display_str(&mut output_str);
            }
            write_stdout_bytes(output_str.as_bytes());
            if output_str.capacity() > MAX_SCRATCH_CAPACITY {
                output_str.clear();
                output_str.shrink_to(256);
            }
        });
        self.get_mut_text_list().clear();
        self
    }
}
