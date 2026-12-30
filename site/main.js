// Idioma: o <head> já escolheu antes de pintar; aqui ficam os botões.
const raiz = document.documentElement;
const titulos = { pt: "SixteeN Pi · videogame para Raspberry Pi 3 B+", en: "SixteeN Pi · a game console for the Raspberry Pi 3 B+" };
function idioma(l) {
  raiz.dataset.lang = l;
  raiz.lang = l === "pt" ? "pt-BR" : "en";
  document.title = titulos[l];
  document.querySelectorAll("[data-idioma]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.idioma === l)));
  document.querySelectorAll("img[data-en]").forEach((i) => {
    i.dataset.pt ??= i.alt;
    i.alt = i.dataset[l];
  });
}
document.querySelectorAll("[data-idioma]").forEach((b) =>
  b.addEventListener("click", () => {
    try { localStorage.setItem("sixteen-pi-lang", b.dataset.idioma); } catch {}
    idioma(b.dataset.idioma);
  })
);
idioma(raiz.dataset.lang);

// O cartucho anda nas batidas do som, com as mesmas curvas do sistema
// (crates/app/src/sfx.rs): [segundo do som, quanto está dentro].
const ENTRA = [[0, 0], [0.3, 0], [0.4, 0.14], [0.52, 0.14], [0.68, 0.62], [0.95, 0.68], [1.08, 1]];
const SAI = [[0, 1], [0.45, 1], [0.55, 0.9], [0.8, 0.86], [0.95, 0.45], [1.05, 0.38], [1.3, 0]];
const tv = document.getElementById("tv");
const cartucho = tv.querySelector(".cartucho");
const sons = { entra: new Audio("snd/insert.wav"), sai: new Audio("snd/eject.wav") };
const parado = matchMedia("(prefers-reduced-motion: reduce)");

function onde(trilha, t) {
  const i = trilha.findIndex((p) => t < p[0]);
  if (i === 0) return trilha[0][1];
  if (i < 0) return trilha.at(-1)[1];
  const [[a, x], [b, y]] = [trilha[i - 1], trilha[i]];
  const u = (t - a) / (b - a);
  return x + (y - x) * u * u * (1.6 - 0.6 * u);
}
// Metade do cartucho entra; encaixado, o console liga.
function por(k) {
  cartucho.style.setProperty("--y", `${k * 50}%`);
  tv.classList.toggle("ligada", k >= 1);
}

function mover(trilha, som, fim) {
  som.currentTime = 0;
  som.play().catch(() => {});
  if (parado.matches) {
    por(trilha.at(-1)[1]);
    return fim();
  }
  const t0 = performance.now();
  requestAnimationFrame(function passo(agora) {
    const t = Math.max(0, agora - t0) / 1000;
    por(onde(trilha, t));
    t < 1.5 ? requestAnimationFrame(passo) : fim();
  });
}
tv.querySelector("button").addEventListener("click", () => {
  if (tv.dataset.estado === "fora") {
    tv.dataset.estado = "entrando";
    mover(ENTRA, sons.entra, () => rotulo("jogo"));
  } else if (tv.dataset.estado === "jogo") {
    tv.dataset.estado = "saindo";
    mover(SAI, sons.sai, () => rotulo("fora"));
  }
});
function rotulo(estado) {
  tv.dataset.estado = estado;
  tv.querySelectorAll("[data-quando]").forEach((s) => (s.hidden = s.dataset.quando !== estado));
}
