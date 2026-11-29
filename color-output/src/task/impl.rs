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
        let mut capacity: usize = 0;
        for text in self.get_text_list().iter() {
            capacity += text.get_text().len() + 48;
        }
        let mut output_str: String = String::with_capacity(capacity);
        for text in self.get_text_list().iter() {
            text.write_display_str(&mut output_str);
        }
        self.get_mut_text_list().clear();
        print!("{output_str}");
        stdout().flush().unwrap();
        self
    }
}
