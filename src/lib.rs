//! Peritaje de un iPhone usado. La biblioteca no imprime nada: la terminal (y más adelante la ventana) van encima.
pub mod cable;
pub mod conexion;
pub mod evaluar;
pub mod firmware;
pub mod guardado;
pub mod informe;
pub mod lectura;
pub mod preguntas;
pub mod tarifas;

/// La única máquina que esta versión sabe peritar.
pub const MODELO: &str = "iPhone16,2";
pub const NOMBRE_MODELO: &str = "iPhone 15 Pro Max";

/// El nombre del teléfono y los de los perfiles los escribe otra persona: fuera los caracteres de control.
pub fn limpio(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !matches!(*c as u32, 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069)).take(200).collect()
}
