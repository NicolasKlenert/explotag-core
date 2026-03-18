use std::fmt::Display;

pub trait Bind<B: Binder + ?Sized> {
    fn bind(self, binder: &mut B)
    where
        Self: Sized;
}

/// Binder trait to use with the bind! macro.
/// A usual implementation implements the necessary function write_str
/// and all basic types for the binder implement Bind (often with the help of a bind_scalar function in binder).
/// Then, all composites of these types can derive Bind.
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

    /// Implement this method if writing char can be faster than converting to str first.
    fn write_char(&mut self, char: char) {
        let mut buffer = [0u8; 4];
        self.write_str(char.encode_utf8(&mut buffer));
    }

    /// Bind a value to the binder (all User Input should be binded!)
    ///
    /// Do not overwrite this method. The Bind traits assumes this function to not be changed.
    fn bind<T>(&mut self, value: T)
    where
        T: Bind<Self>,
    {
        value.bind(self);
    }

    /// API is used for binding. The placeholder (if there exists one) is added to the string for binding a value.
    /// cnt parameter is the number of placeholder one should insert.
    fn placeholder(&mut self, cnt: usize) {
        self.write_str("?");
        for _ in 1..cnt {
            self.write_str(", ?");
        }
    }

    // Instead of  more API, each implementation can be "smarter" -> binding multiple one after another creates the seperators.
    // /// API is used when binding structs with mutliple values. They may call this function.
    // ///
    // /// The default function adds a seperator between each bind.
    // fn bind_multiple<I>(&mut self, iter: I)
    // where
    //     I: IntoIterator<Item: Bind<Self>>,
    // {
    //     let mut first = true;
    //     for item in iter {
    //         if !first {
    //             self.seperator();
    //         }
    //         first = false;
    //         self.bind(item);
    //     }
    // }

    /// API used for binding. Seperators are so often used, it just makes sense.
    fn seperator(&mut self) {
        self.write_str(", ");
    }
}
