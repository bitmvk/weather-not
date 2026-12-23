# Called from Rust by name, which R8 cannot see.
-keep class io.github.bitmvk.weathernot.MainActivity { *; }

# Calls Rust, which looks for it by name.
-keep class io.github.bitmvk.weathernot.Widgets { *; }
