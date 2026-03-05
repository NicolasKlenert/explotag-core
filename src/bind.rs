use std::fmt::Display;

pub trait Bind<B: Binder + ?Sized> {
    fn bind(self, binder: &mut B)
    where
        Self: Sized;
}

pub trait Binder {
    /// Write raw text into the binder (SQL fragment, etc.)
    ///
    /// ### Warning: Beware Injection Vulnerabilities and Untrusted Input!
    fn write_str(&mut self, s: &str);

    /// Write raw text into the binder (SQL fragment, etc.)
    ///
    /// May be a string or anything that implements `Display`.
    /// You can also use `format_args!()` here to push a formatted string without an intermediate
    /// allocation.
    ///
    /// ### Warning: Beware Injection Vulnerabilities and Untrusted Input!
    fn write(&mut self, text: impl Display) {
        // local adaptor to implement write method
        struct Adapter<'a, B: ?Sized>(&'a mut B);

        impl<B: Binder + ?Sized> std::fmt::Write for Adapter<'_, B> {
            fn write_str(&mut self, s: &str) -> std::fmt::Result {
                self.0.write_str(s);
                Ok(())
            }
        }

        use std::fmt::Write;
        write!(Adapter(self), "{}", text).expect("error when formatting `text`");
    }

    /// Bind a value to the binder (all User Input should be binded!)
    fn bind<T>(&mut self, value: T)
    where
        T: Bind<Self>,
    {
        value.bind(self);
    }
}
