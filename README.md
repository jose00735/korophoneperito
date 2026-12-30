# korophoneperito

Revisa un **iPhone 15 Pro Max** usado antes de comprarlo y saca un reporte con el veredicto y cuánto se devalúa.
Solo conoce ese modelo. Tiene una ventana dibujada por Servo, con el aspecto de iTunes, y un programa de terminal; los dos usan la misma biblioteca y los mismos peritajes guardados.

    korophoneperito-ventana                                   la ventana («korophoneperito» en el menú)
    korophoneperito --precio 2800000 --pedido 2500000         en la terminal

1. Conecta el iPhone con un cable de datos, desbloquéalo y toca «Confiar».
2. El programa lee lo que puede por el cable.
3. Te guía por lo que solo se ve en la pantalla o con las manos.
4. «Lanzar reporte» guarda el reporte (`.html` para imprimir, `.json` para rehacerlo con `--desde`) en `Documentos/korophoneperito`.

En la ventana cada respuesta se guarda al momento. Si el mismo iPhone se revisa otra vez el mismo día, conserva las respuestas; otro día empieza de cero, porque pudo cambiar.

## Qué mira

| | Por el cable | Con tus ojos |
|---|---|---|
| Bloqueos | activación, Buscar, supervisión y perfiles de empresa | cuenta de Apple, IMEI reportado, `*#06#`, operador |
| Identidad | modelo, origen (nuevo, reacondicionado, reemplazo), capacidad, IMEI bien formado | |
| Firmware | iOS oficial, beta o alterado; módem; jailbreak | |
| Batería | salud, ciclos, capacidad de fábrica | la cifra de iOS, que se cruza con la del cable |
| Piezas | qué piezas dan su número de serie; validación de cámaras y Face ID | «Historial de piezas y servicio» |
| Averías | reinicios por fallo y su posible causa | pantalla, táctil, cristales, marco, humedad, sonido, cámaras, red, carga |

## El aspecto

iTunes sobre OS X Mavericks, con el marco de ventana de tu escritorio. Los tonos de los controles están medidos en [macOSMavericksTheme](https://github.com/MoonPadUSer/macOSMavericksTheme) y escritos aquí en CSS propio.
`herramientas/traer-mavericks.sh` trae además tres iconos originales a `~/.local/share/korophoneperito/mavericks`. Son de Apple y ese repositorio no tiene licencia: no van en el proyecto ni en el paquete. `--quitar` los borra, y sin ellos la ventana usa sus propios dibujos.

## Lo que no puede prometer

- **El cable no prueba que una pieza sea la de fábrica.** Eso lo compara Apple con sus registros y lo enseña el historial de piezas de iOS.
- **Un «Buscar desactivado» leído por el cable no basta**: hay iPhones bloqueados que contestan eso. Hay que verlo borrado y activándose sin la cuenta de nadie.
- **El IMEI lo consultas tú** en [imeicolombia.com.co](https://www.imeicolombia.com.co) (pide un captcha). El programa no envía IMEI ni serie a ningún sitio; por red solo pide la lista de iOS del modelo a ipsw.me (`--sin-red` lo evita).
- **Los porcentajes son un criterio propio**, apoyado en precios de reparación y retoma publicados. `korophoneperito --tarifas` los muestra y dice cómo cambiarlos.
- Si falta algo imprescindible, el veredicto es «incompleto», nunca «conforme».

## Cómo se calcula

Cada hallazgo tiene una rebaja mínima y máxima. En una misma zona (pantalla, batería…) solo cuenta la peor, y cada zona rebaja sobre lo que queda de la anterior. Un bloqueo no se convierte en descuento: es «no lo compres».

## Desarrollo

`cargo test` corre el programa contra un iPhone simulado (`tests/iphone_falso.py`). `./make-arch-package.sh` hace el paquete.
`src/cable.rs` habla con libimobiledevice, `lectura.rs` lee, `preguntas.rs` tiene la guía, `evaluar.rs` decide, `informe.rs` escribe. `main.rs` es solo la terminal.
`ventana/` es la ventana: `motor.rs` vigila el cable y guarda, `api.rs` contesta a la interfaz (`ui/`), que no tiene acceso a la red.
`tests/ventana.sh` la abre en una pantalla invisible con el iPhone simulado y saca fotos; con `PUNTERO` y `CLICS` hace clics de verdad.

## Fuentes

- Apple: [historial de piezas](https://support.apple.com/en-us/102658), [comprar un iPhone usado](https://support.apple.com/en-us/104999), [baterías](https://support.apple.com/en-us/106348)
- iFixit: [reinicios por fallo](https://www.ifixit.com/Wiki/iPhone_Kernel_Panics)
- Claves de las piezas: [go-ios #909](https://github.com/danielpaulus/go-ios/pull/909)
- «Buscar» por el cable no es fiable: [libideviceactivation #33](https://github.com/libimobiledevice/libideviceactivation/issues/33)
