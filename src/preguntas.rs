//! Lo que ningún cable puede contestar: se mira en la pantalla del iPhone o con las manos.
use crate::evaluar::Estado::{self, *};
use crate::lectura::Lectura;
use std::collections::BTreeMap;

/// Pregunta → número de la opción escogida. Lo que se saltó no está.
pub type Respuestas = BTreeMap<String, usize>;

pub struct Opcion {
    pub texto: &'static str,
    pub estado: Estado,
    pub tarifa: Option<&'static str>,
}
pub struct Pregunta {
    pub id: &'static str,
    pub grupo: &'static str,
    pub titulo: &'static str,
    pub como: &'static str,
    pub opciones: Vec<Opcion>,
    /// Sin su respuesta no se puede dar el visto bueno.
    pub critica: bool,
}

fn p(id: &'static str, grupo: &'static str, titulo: &'static str, como: &'static str, critica: bool, opciones: &[(&'static str, Estado, &'static str)]) -> Pregunta {
    let opciones = opciones.iter().map(|(texto, estado, t)| Opcion { texto, estado: *estado, tarifa: (!t.is_empty()).then_some(*t) }).collect();
    Pregunta { id, grupo, titulo, como, opciones, critica }
}

pub fn todas() -> Vec<Pregunta> {
    let historial = "Ajustes > General > Información > «Historial de piezas y servicio». Si esa sección no aparece, no hay cambios registrados.";
    let pieza = |id, titulo, t: [&'static str; 4]| p(id, "Piezas", titulo, historial, true, &[
        ("No aparece: nunca se cambió", Bien, ""),
        ("Pieza original de Apple", Info, t[0]),
        ("Usada (viene de otro iPhone)", Aviso, t[1]),
        ("Finalizar reparación", Aviso, t[2]),
        ("Desconocida", Falla, t[3]),
    ]);
    vec![
        p("icloud", "Bloqueos", "Cuenta de Apple y Buscar", "Ajustes: arriba no debe haber ninguna cuenta. Lo seguro: que el vendedor lo borre delante de ti (Ajustes > General > Transferir o restablecer > Borrar contenido y ajustes) y ver que arranca en «Hola» y se activa sin pedir la cuenta de nadie.", true, &[
            ("Borrado delante de mí: se activa sin pedir cuenta", Bien, ""),
            ("Sin cuenta puesta, pero no lo he visto borrarse", SinDato, ""),
            ("Todavía tiene la cuenta del vendedor", Bloqueo, ""),
            ("Pide la cuenta o dice «Bloqueado para el propietario»", Bloqueo, ""),
        ]),
        p("imei_lista", "Bloqueos", "Reporte por robo o pérdida", "Consulta cada IMEI en https://www.imeicolombia.com.co (sitio que enlazan la CRC y MinTIC). Solo cubre Colombia.", true, &[
            ("Sin reporte", Bien, ""),
            ("Reportado, duplicado o inválido", Bloqueo, ""),
        ]),
        p("imei_igual", "Bloqueos", "IMEI marcado en pantalla", "Marca *#06# en la app Teléfono y compáralo con el IMEI de este reporte (y con la caja o factura, si la hay).", true, &[
            ("Coincide", Bien, ""),
            ("No coincide", Bloqueo, ""),
        ]),
        p("operador", "Bloqueos", "Bloqueo de operador", "Ajustes > General > Información > «Bloqueo de operador».", true, &[
            ("Sin restricciones de SIM", Bien, ""),
            ("Bloqueado a un operador", Falla, "operador.bloqueado"),
        ]),
        p("empresa", "Bloqueos", "Gestión remota", "Ajustes > General > VPN y gestión de dispositivos. En Ajustes tampoco debe decir «Este iPhone está supervisado».", true, &[
            ("Nada", Bien, ""),
            ("Hay un perfil de gestión o dice supervisado", Bloqueo, ""),
        ]),
        pieza("pieza_bateria", "Historial: batería", ["bateria.genuina", "bateria.usada", "bateria.sin_terminar", "bateria.desconocida"]),
        pieza("pieza_pantalla", "Historial: pantalla", ["pantalla.genuina", "pantalla.usada", "pantalla.sin_terminar", "pantalla.desconocida"]),
        pieza("pieza_trasera", "Historial: cámaras traseras", ["trasera.camara_genuina", "trasera.camara_usada", "trasera.camara_sin_terminar", "trasera.camara_desconocida"]),
        pieza("pieza_frontal", "Historial: cámara frontal", ["frontal.camara_genuina", "frontal.camara_usada", "frontal.camara_sin_terminar", "frontal.camara_desconocida"]),
        p("pieza_placa", "Piezas", "Historial: placa lógica", historial, true, &[
            ("No aparece: nunca se cambió", Bien, ""),
            ("Pieza original de Apple", Info, "placa.reemplazada"),
            ("No verificada o desconocida", Falla, "placa.no_verificada"),
        ]),
        p("salud", "Batería", "Capacidad máxima que muestra iOS", "Ajustes > Batería > Salud de la batería.", false, &[
            ("90 % o más", Bien, ""),
            ("86 a 89 %", Info, "bateria.86_89"),
            ("80 a 85 %", Aviso, "bateria.80_85"),
            ("Menos de 80 %, o dice «Servicio»", Falla, "bateria.menos_80"),
            ("No la muestra o no puede verificarla", Falla, "bateria.desconocida"),
        ]),
        p("cristal", "Estado físico", "Cristal de la pantalla", "Sin funda ni protector, con luz de lado.", false, &[
            ("Limpio", Bien, ""), ("Rayado", Info, "pantalla.rayada"), ("Roto o astillado", Falla, "pantalla.rota"),
        ]),
        p("imagen", "Estado físico", "Imagen de la pantalla", "Abre una foto blanca y otra negra a todo brillo: busca líneas, manchas, verdes o sombras fijas.", false, &[
            ("Pareja", Bien, ""), ("Líneas, manchas o quemado", Falla, "pantalla.manchas"),
        ]),
        p("tactil", "Estado físico", "Táctil", "Mantén el dedo en un icono hasta que tiemble y arrástralo por toda la pantalla, esquinas incluidas.", false, &[
            ("Responde en todas partes", Bien, ""), ("Se suelta o hay zonas muertas", Falla, "pantalla.tactil"),
        ]),
        p("trasera", "Estado físico", "Cristal trasero", "Mira también los anillos de las cámaras y si la tapa quedó mal pegada.", false, &[
            ("Bien", Bien, ""), ("Roto o mal pegado", Falla, "cristal.trasero"),
        ]),
        p("chasis", "Estado físico", "Marco de titanio", "Ponlo boca abajo en una mesa plana: no debe cojear. Mira golpes en las esquinas y la unión con la pantalla.", false, &[
            ("Bien", Bien, ""), ("Golpes o marcas", Info, "chasis.golpes"), ("Doblado o abierto", Falla, "chasis.doblado"),
        ]),
        p("agua", "Estado físico", "Humedad", "Con linterna en la ranura de la SIM: el indicador debe ser blanco, no rojo. Los modelos de EE. UU. no tienen bandeja: busca vaho en las cámaras y óxido en el puerto.", false, &[
            ("Sin señales", Bien, ""), ("Indicador rojo, vaho u óxido", Falla, "agua.indicios"),
        ]),
        p("faceid", "Funciones", "Face ID", "Regístrate una cara de prueba: Ajustes > Face ID y código. Debe terminar y desbloquear.", false, &[
            ("Funciona", Bien, ""), ("No funciona o da aviso", Falla, "frontal.faceid"),
        ]),
        p("cam_traseras", "Funciones", "Cámaras traseras y flash", "Foto a 0,5x, 1x y 5x, cambiando el enfoque de cerca a lejos; un video en movimiento; el flash.", false, &[
            ("Todas bien", Bien, ""), ("Alguna falla, tiembla o tiene manchas", Falla, "trasera.camara_falla"),
        ]),
        p("cam_frontal", "Funciones", "Cámara frontal", "Una foto y un video con retrato.", false, &[
            ("Bien", Bien, ""), ("Falla o sale borrosa", Falla, "frontal.camara_falla"),
        ]),
        p("sonido", "Funciones", "Sonido y micrófonos", "Música por los dos altavoces; una nota de voz; un video con sonido; una llamada con y sin altavoz.", false, &[
            ("Todo se oye limpio", Bien, ""), ("Algo no se oye o distorsiona", Falla, "sonido.falla"),
        ]),
        p("botones", "Funciones", "Botones y vibración", "Volumen, encendido, botón de Acción y vibración.", false, &[
            ("Todos responden", Bien, ""), ("Alguno falla", Falla, "botones.falla"),
        ]),
        p("senal", "Funciones", "Red móvil", "Pon tu propia SIM o eSIM: llama y navega con el Wi-Fi apagado.", true, &[
            ("Llama y navega", Bien, ""), ("Sin servicio o se cae", Falla, "placa.senal"),
        ]),
        p("radio", "Funciones", "Wi-Fi, Bluetooth y GPS", "Conéctate a una red, a unos audífonos, y abre Mapas.", false, &[
            ("Bien", Bien, ""), ("Algo falla", Falla, "placa.radio"),
        ]),
        p("carga", "Funciones", "Carga por cable", "Carga con el cable puesto en las dos posiciones, sin moverse al tocarlo.", false, &[
            ("Bien", Bien, ""), ("Falla o queda flojo", Falla, "puerto.falla"),
        ]),
        p("inalambrica", "Funciones", "Carga inalámbrica", "Con un cargador MagSafe o Qi, si hay uno a mano.", false, &[
            ("Carga", Bien, ""), ("No carga", Falla, "inalambrica.falla"),
        ]),
    ]
}

/// La pista que da el cable para contestar mejor.
pub fn pista(id: &str, l: &Lectura) -> Option<String> {
    match id {
        "imei_lista" | "imei_igual" => l.imei.as_ref().map(|i| format!("IMEI: {i}{}", l.imei2.as_ref().map(|i| format!("  ·  IMEI 2: {i}")).unwrap_or_default())),
        "salud" => l.bateria.as_ref().and_then(|b| b.salud()).map(|s| format!("Por el cable calculo {s} %; iOS puede mostrar unos puntos distinto.")),
        _ => None,
    }
}
