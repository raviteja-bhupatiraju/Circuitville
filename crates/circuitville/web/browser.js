export function status_error(message) {
    if (typeof document === 'undefined') return;
    const banner = document.getElementById('notice');
    if (banner) { banner.textContent = message; banner.hidden = false; }
}
export function download(name, bytes) {
    const url = URL.createObjectURL(new Blob([bytes], {type: 'application/octet-stream'}));
    const anchor = document.createElement('a');
    anchor.href = url; anchor.download = name; document.body.append(anchor); anchor.click(); anchor.remove();
    setTimeout(() => URL.revokeObjectURL(url), 30000);
}
export function pick(accept) {
    return new Promise((resolve, reject) => {
        const input = document.createElement('input'); input.type = 'file'; input.accept = accept;
        input.style.display = 'none'; document.body.append(input);
        input.addEventListener('cancel', () => { input.remove(); resolve(null); }, {once: true});
        input.addEventListener('change', async () => {
            try {
                const file = input.files[0];
                resolve(file ? {name: file.name, bytes: new Uint8Array(await file.arrayBuffer())} : null);
            } catch (e) { reject(e); } finally { input.remove(); }
        }, {once: true});
        input.click();
    });
}
let audio, oscillator, gain, lastFrequency = -1;
function context() {
    if (!audio) audio = new AudioContext();
    if (audio.state === 'suspended') audio.resume().catch(() => {});
    return audio;
}
export function sound(kind, volume) {
    if (typeof window === 'undefined' || volume <= 0) return;
    try {
        const ctx = context(), osc = ctx.createOscillator(), g = ctx.createGain();
        osc.frequency.value = [523, 784, 1047, 1800, 880, 294][kind] || 523;
        g.gain.setValueAtTime(volume * .12, ctx.currentTime);
        g.gain.exponentialRampToValueAtTime(.0001, ctx.currentTime + .25);
        osc.connect(g).connect(ctx.destination); osc.start(); osc.stop(ctx.currentTime + .25);
    } catch (_) { /* Audio may require a user gesture. */ }
}
export function buzzer(frequency, volume) {
    if (typeof window === 'undefined' || (frequency <= 0 && !oscillator)) return;
    try {
        if (!oscillator) {
            const ctx = context(); oscillator = ctx.createOscillator(); gain = ctx.createGain();
            gain.gain.value = 0; oscillator.type = 'square'; oscillator.connect(gain).connect(ctx.destination); oscillator.start();
        }
        if (frequency !== lastFrequency) { oscillator.frequency.value = Math.max(1, frequency); lastFrequency = frequency; }
        gain.gain.value = frequency > 0 ? volume * .06 : 0;
    } catch (_) {}
}

export function open_guide() { window.open(new URL('./tutorial/index.html', window.location.href), '_blank', 'noopener'); }
