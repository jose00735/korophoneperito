"use strict";
const $ = id => document.getElementById(id);
// Los nombres los escribe el dueño del iPhone: siempre como texto, nunca como HTML
const h = (tag, props = {}, ...kids) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) if (k.startsWith("on") || k === "className" || k === "disabled") e[k] = v; else if (v !== undefined) e.setAttribute(k, v);
  e.append(...kids.filter(k => k !== null && k !== undefined));
  return e;
};
const SIGNO = { Bien: "✓", Info: "i", Aviso: "!", Falla: "✗", Bloqueo: "✗", SinDato: "?" };
const DICE = { Bien: "Bien", Info: "Dato", Aviso: "Atención", Falla: "Falla", Bloqueo: "Bloqueo", SinDato: "Sin comprobar" };
const COLOR = { NoComprar: "rojo", Incompleto: "ambar", Negociar: "ambar", Conforme: "verde" };
const CORTO = { NoComprar: "No comprar", Incompleto: "Incompleto", Negociar: "Negociar", Conforme: "Conforme" };
const marca = s => h("span", { className: "m " + s, "aria-hidden": "true" }, SIGNO[s]);
let s = null, tab = "resumen", num = 0, filtro = "todo", viendo = false, fase = "", error = "";

async function pedir(que, datos = {}) {
  const r = await fetch("/" + que + "?" + new URLSearchParams(datos));
  if (!r.ok) throw new Error(await r.text());
  const nuevo = await r.json();
  if (nuevo.v && (!s || nuevo.v >= s.v)) { s = nuevo; pintar(); }
  return nuevo;
}
const hacer = (que, datos) => pedir(que, datos).then(r => { if (error) { error = ""; avisar(); } return r; }).catch(e => { error = e.message; avisar(); });
function avisar() { const t = error || s?.aviso || ""; $("aviso").textContent = t; $("aviso").hidden = !t; }

function espera() {
  const m = s.modelo;
  return {
    nada: s.texto === "cable" ? ["Sigo sin ver el iPhone", "Muchos cables solo cargan. Prueba con otro cable, y en un puerto de la parte trasera del computador."] : ["Conecta el iPhone", `Por USB y desbloqueado. Esta versión revisa el ${m}. Solo lee: no le cambia nada.`],
    varios: ["Hay varios dispositivos", "Deja conectado solo el iPhone que vas a comprar."],
    otro: [`No es un ${m}`, `Este es un ${s.texto}, y esta versión solo sabe revisar el ${m}. Si te lo venden como ${m}, no lo compres.`],
    clave: ["Desbloquea el iPhone", "Pon su código y déjalo con la pantalla encendida."],
    confiar: ["Toca «Confiar» en el iPhone", "Pregunta si confías en este computador. Acepta y pon el código."],
    noconfio: ["El iPhone no confió", "Desconéctalo, conéctalo de nuevo y toca «Confiar»."],
    error: ["No me deja conectarme", `Desconéctalo y vuelve a conectarlo (código ${s.texto}).`],
    leyendo: ["Leyendo el iPhone", "No lo desconectes."],
  }[s.fase];
}

function pintar() {
  const a = s.actual;
  if (s.fase !== fase) { if (fase === "leyendo" && s.fase === "listo") { tab = "resumen"; num = 0; } fase = s.fase; viendo = false; }
  // Con un peritaje abierto, desconectar el iPhone no lo quita de la vista
  const e = espera(), tapa = !a || (!viendo && !["listo", "nada", "leyendo"].includes(s.fase));
  $("espera").hidden = !tapa; $("abierto").hidden = tapa; $("valor").hidden = tapa;
  if (e) { $("espera1").textContent = e[0]; $("espera2").textContent = e[1]; }
  const con = ["clave", "confiar", "leyendo"].includes(s.fase);
  $("espera").className = con ? "telefono" : ""; const src = con ? "/iphone.svg" : "/cable.svg";
  if ($("dibujo").getAttribute("src") !== src) $("dibujo").src = src;
  const leyendo = s.fase === "leyendo";
  $("releer").disabled = leyendo || s.fase === "nada"; $("reporte").disabled = tapa;
  $("barra").hidden = !leyendo; $("barra").firstChild.style.width = Math.max(4, s.avance * 100) + "%";
  if (leyendo) lcd("Leyendo el iPhone", s.texto);
  else if (tapa) lcd("korophoneperito", e ? e[0] : "");
  else lcd(a.titular, a.conectado ? a.cuentas[0][0] + ": " + a.cuentas[0][1] : "Peritaje del " + a.fecha + ", sin el iPhone conectado");
  lado(); avisar();
  if (tapa) return;
  const foco = document.activeElement?.dataset?.k;
  valor(a); pestana();
  if (foco) document.querySelector(`[data-k="${foco}"]`)?.focus();
}
function lcd(a, b) { $("lcd1").textContent = a; $("lcd2").textContent = b; }

function lado() {
  const a = s.actual, fila = (id, b, t, on) => h("button", { className: "fila", "data-k": "f" + id, "aria-current": String(on), onclick: () => { viendo = true; hacer("abrir", { id }); } }, h("img", { src: "/arte/documento", alt: "" }), h("div", {}, h("b", {}, b), h("span", {}, t)));
  const con = a?.conectado;
  $("dispositivos").replaceChildren(con ? h("button", { className: "fila", "aria-current": "true", onclick: () => ir("resumen") }, h("img", { src: "/iphone.svg", alt: "" }), h("div", {}, h("b", {}, a.lectura.nombre || "iPhone"), h("span", {}, s.modelo)))
    : h("p", {}, s.fase === "nada" ? "Ninguno conectado" : s.fase === "listo" ? "Conectado" : "Conectando…"));
  $("guardados").replaceChildren(...s.lista.length ? s.lista.map(g => fila(g.id, g.nombre, g.fecha.slice(0, 10) + " · " + CORTO[g.veredicto], a?.id === g.id && !con)) : [h("p", {}, "Aquí quedan los que hagas")]);
}

function pestana() {
  for (const b of document.querySelectorAll("[data-tab]")) { const on = b.dataset.tab === tab; b.setAttribute("aria-selected", on); b.tabIndex = on ? 0 : -1; $("p-" + b.dataset.tab).hidden = !on; }
  // Solo se dibuja lo que se ve
  if (s?.actual) ({ resumen, comprobar, detalles, precio })[tab](s.actual);
}
function ir(t) { if (t !== tab) document.querySelector("main").scrollTop = 0; tab = t; pestana(); }
const copiar = q => h("button", { className: "enlace", "data-k": "c" + q, onclick: async e => { const b = e.target; if (await hacer("copiar", { q })) { b.textContent = "Copiado"; setTimeout(() => b.textContent = "Copiar", 1500); } } }, "Copiar");

function resumen(a) {
  const l = a.lectura, cap = a.peritaje.hallazgos.find(x => x.titulo === "Capacidad"), no = "No lo dijo";
  $("nombre").textContent = l.nombre || "iPhone";
  const datos = [["Modelo", s.modelo + (cap?.estado === "Bien" ? ", " + cap.detalle : "")], ["Versión de iOS", l.ios ? `${l.ios} (${l.build || "?"})` : no], ["Batería", a.salud ? `${a.salud} %` + (l.bateria.ciclos ? `, ${l.bateria.ciclos} ciclos` : "") : no],
    ["Número de serie", l.serie, "serie"], ["IMEI", l.imei, "imei"], ["IMEI 2", l.imei2, "imei2"], ["Revisado", a.fecha]];
  $("datos").replaceChildren(...datos.flatMap(([k, v, c]) => k === "IMEI 2" && !v ? [] : [h("dt", {}, k), h("dd", {}, v || no, v && c ? copiar(c) : null)]));
  const p = a.peritaje, falta = a.preguntas.filter(q => a.respuestas[q.id] === undefined).length;
  $("veredicto").className = "caja " + COLOR[p.veredicto];
  $("titular").textContent = a.titular; $("motivo").textContent = a.motivo + (p.pendientes.length ? " Falta: " + p.pendientes.join(", ") + "." : "");
  $("seguir").textContent = falta ? `Continuar: ${falta === 1 ? "queda 1 comprobación" : "quedan " + falta + " comprobaciones"}` : "Repasar las respuestas";
  const malos = p.hallazgos.filter(x => ["Bloqueo", "Falla", "Aviso"].includes(x.estado)).sort((x, y) => orden(x) - orden(y));
  $("malos").replaceChildren(...malos.length ? malos.map(x => h("li", {}, marca(x.estado), h("span", {}, h("b", {}, x.titulo + ". "), x.detalle))) : [h("li", {}, marca("Bien"), h("span", {}, "Nada malo hasta ahora."))]);
}
const orden = x => ["Bloqueo", "Falla", "Aviso"].indexOf(x.estado);

function comprobar(a) {
  const all = a.preguntas; num = Math.min(num, all.length - 1);
  const kids = []; let g = "";
  all.forEach((q, i) => {
    if (q.grupo !== g) kids.push(h("h3", {}, g = q.grupo));
    const r = a.respuestas[q.id];
    kids.push(h("button", { "data-k": "q" + i, className: i % 2 ? "par" : "", "aria-current": String(i === num), onclick: () => pregunta(i) }, marca(r === undefined ? "SinDato" : q.opciones[r].estado), q.titulo));
  });
  $("indice").replaceChildren(...kids);
  const q = all[num], r = a.respuestas[q.id];
  $("donde").textContent = `${num + 1} de ${all.length} · ${q.grupo}${q.critica ? " · Imprescindible" : ""}`;
  $("que").textContent = q.titulo; $("como1").textContent = q.como; $("ajustes").hidden = !q.como.startsWith("Ajustes"); $("pista").textContent = q.pista || ""; $("pista").hidden = !q.pista;
  const web = (t, d) => h("button", { className: "metal chico", "data-k": "w" + d, onclick: () => hacer("enlace", { q: d }) }, t);
  $("ayudas").replaceChildren(...q.id === "imei_lista" ? [web("Abrir imeicolombia.com.co", "imei"), h("button", { className: "metal chico", "data-k": "wc1", onclick: () => hacer("copiar", { q: "imei" }) }, "Copiar IMEI"), ...a.lectura.imei2 ? [h("button", { className: "metal chico", "data-k": "wc2", onclick: () => hacer("copiar", { q: "imei2" }) }, "Copiar IMEI 2")] : []] : q.id === "pieza_bateria" ? [web("Ver garantía en Apple", "garantia")] : []);
  $("opciones").replaceChildren(...q.opciones.map((o, i) => h("button", { "data-k": "o" + i, "aria-pressed": String(r === i), onclick: () => responder(i) }, h("kbd", {}, String(i + 1)), o.texto)));
  $("antes").disabled = num === 0; $("quitar").disabled = r === undefined; $("despues").textContent = num === all.length - 1 ? "Ir al precio" : r === undefined ? "Saltar" : "Siguiente";
}
function pregunta(i) { num = i; if (tab === "comprobar") comprobar(s.actual); document.querySelector("main").scrollTop = 0; }
async function responder(i) {
  const q = s.actual.preguntas[num], aqui = num;
  if (!await hacer("responder", { id: q.id, n: i })) return;
  // Un momento para ver lo escogido, y a la siguiente
  setTimeout(() => { if (num === aqui && tab === "comprobar") siguiente(); }, 350);
}
function siguiente() { if (num < s.actual.preguntas.length - 1) pregunta(num + 1); else ir("precio"); }

function detalles(a) {
  for (const b of document.querySelectorAll("[data-filtro]")) b.setAttribute("aria-pressed", b.dataset.filtro === filtro);
  const ver = { todo: () => true, malo: x => ["Aviso", "Falla", "Bloqueo"].includes(x.estado), falta: x => x.estado === "SinDato" }[filtro];
  const filas = []; let g = "", n = 0;
  for (const x of a.peritaje.hallazgos.filter(ver)) {
    if (x.grupo !== g) { filas.push(h("tr", { className: "grupo" }, h("td", { colspan: 4 }, g = x.grupo))); n = 0; }
    filas.push(h("tr", { className: n++ % 2 ? "" : "par" }, h("td", {}, marca(x.estado), DICE[x.estado]), h("td", {}, x.titulo), h("td", {}, x.detalle), h("td", {}, x.por_cable ? "Cable" : x.estado === "SinDato" ? "" : "Tú")));
  }
  $("filas").replaceChildren(...filas.length ? filas : [h("tr", {}, h("td", { colspan: 4 }, "Nada por aquí."))]);
}

const miles = n => n == null ? "" : String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, ".");
function precio(a) {
  for (const [id, v] of [["mercado", miles(a.precio)], ["pedido", miles(a.pedido)], ["moneda", a.moneda]]) if (document.activeElement !== $(id) && $(id).dataset.de !== a.id + v) { $(id).value = v; $(id).dataset.de = a.id + v; }
  $("cuentas").replaceChildren(...a.cuentas.flatMap(([k, v]) => [h("dt", {}, k), h("dd", {}, h("b", {}, v))]));
  const r = a.peritaje.rebajas;
  $("rebajas").replaceChildren(...r.length ? r.map(x => h("tr", {}, h("td", {}, x.motivo), h("td", {}, `${x.minimo} a ${x.maximo} %`), h("td", {}, x.base))) : [h("tr", {}, h("td", {}, "Por ahora nada lo rebaja."))]);
  $("notas").replaceChildren(...s.notas.map(n => h("li", {}, n)));
}

function valor(a) {
  const p = a.peritaje, [x, y, z] = $("tubo").children, partes = [100 - p.maximo, p.maximo - p.minimo, p.minimo];
  [x, y, z].forEach((e, i) => e.style.width = partes[i] + "%");
  const no = p.veredicto === "NoComprar"; $("tubo").className = no ? "bloqueado" : "";
  const dice = n => a.precio ? `$ ${miles(Math.round(a.precio * n / 100 / 1e4) * 1e4 || a.precio * n / 100)}` : `${Math.round(n)} %`;
  const item = (c, t) => h("span", {}, h("i", { className: c }), t);
  $("leyenda").replaceChildren(...no ? [h("span", {}, "Bloqueado: no pagues nada hasta que se resuelva")] : [item("seguro", "Vale seguro: " + dice(partes[0])), ...p.maximo > p.minimo ? [item("duda", "En duda: " + dice(partes[1]))] : [], ...p.minimo > 0 ? [item("perdido", "Perdido: " + dice(partes[2]))] : [], ...p.veredicto === "Incompleto" ? [h("span", {}, "(faltan comprobaciones)")] : []]);
}

for (const b of document.querySelectorAll("[data-tab]")) b.onclick = () => ir(b.dataset.tab);
$("tabs").onkeydown = e => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (!d) return; const all = [...document.querySelectorAll("[data-tab]")], b = all[(all.findIndex(x => x.dataset.tab === tab) + d + all.length) % all.length]; ir(b.dataset.tab); b.focus(); };
for (const b of document.querySelectorAll("[data-filtro]")) b.onclick = () => { filtro = b.dataset.filtro; detalles(s.actual); };
$("releer").onclick = () => hacer("releer");
$("carpeta").onclick = () => hacer("carpeta");
$("reporte").onclick = async () => { if (await hacer("reporte")) lcd("Reporte guardado y abierto en el navegador", "Está en Documentos/korophoneperito. Lleva el IMEI: cuidado con quién lo compartes"); };
$("seguir").onclick = () => { const i = s.actual.preguntas.findIndex(q => s.actual.respuestas[q.id] === undefined); pregunta(Math.max(0, i)); ir("comprobar"); };
$("antes").onclick = () => pregunta(num - 1);
$("despues").onclick = siguiente;
$("quitar").onclick = () => hacer("responder", { id: s.actual.preguntas[num].id });
$("precios").onsubmit = async e => {
  e.preventDefault(); $("mal").textContent = "";
  try { for (const i of ["mercado", "pedido", "moneda"]) delete $(i).dataset.de; await pedir("precio", { mercado: $("mercado").value, pedido: $("pedido").value, moneda: $("moneda").value }); }
  catch (x) { $("mal").textContent = x.message; }
};
document.addEventListener("keydown", e => {
  if (tab !== "comprobar" || !s?.actual || $("abierto").hidden || e.target.tagName === "INPUT" || e.ctrlKey || e.altKey) return;
  const n = +e.key - 1; if (n >= 0 && n < s.actual.preguntas[num].opciones.length) responder(n);
});
const mirar = () => pedir("estado", { v: s ? s.v : 0 }).catch(() => {}).then(() => setTimeout(mirar, 600));
mirar();
