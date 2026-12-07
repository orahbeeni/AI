// A tiny terminal model: enough to show Mutagen's output, which redraws status lines with "\r" and erases with
// ESC[K, without pulling in a full terminal emulator.

export class Term {
  lines: string[] = [""];
  col = 0;

  write(data: string) {
    let i = 0;
    while (i < data.length) {
      const c = data[i];
      if (c === "\x1b") {
        // CSI: ESC [ params final
        if (data[i + 1] === "[") {
          let j = i + 2;
          while (j < data.length && !/[@-~]/.test(data[j])) j++;
          const final = data[j];
          const params = data.slice(i + 2, j);
          if (final === "K") {
            const cur = this.lines[this.lines.length - 1];
            if (params === "" || params === "0") this.lines[this.lines.length - 1] = cur.slice(0, this.col);
            else if (params === "2") this.lines[this.lines.length - 1] = "";
          } else if (final === "G") {
            this.col = Math.max(0, (parseInt(params) || 1) - 1);
          } else if (final === "J" && params === "2") {
            this.lines = [""];
            this.col = 0;
          }
          i = j + 1;
          continue;
        }
        if (data[i + 1] === "]") {
          // OSC: skip to BEL or ESC \
          let j = i + 2;
          while (j < data.length && data[j] !== "\x07" && !(data[j] === "\x1b" && data[j + 1] === "\\")) j++;
          i = data[j] === "\x07" ? j + 1 : j + 2;
          continue;
        }
        i += 2;
        continue;
      }
      if (c === "\r") {
        this.col = 0;
      } else if (c === "\n") {
        this.lines.push("");
        this.col = 0;
      } else if (c === "\b") {
        this.col = Math.max(0, this.col - 1);
      } else if (c >= " " || c === "\t") {
        const cur = this.lines[this.lines.length - 1];
        const padded = cur.length < this.col ? cur + " ".repeat(this.col - cur.length) : cur;
        this.lines[this.lines.length - 1] = padded.slice(0, this.col) + c + padded.slice(this.col + 1);
        this.col++;
      }
      i++;
    }
    if (this.lines.length > 2000) this.lines = this.lines.slice(-2000);
  }

  text() {
    return this.lines.map((l) => l.trimEnd()).join("\n");
  }

  /** The last non-empty line, e.g. a prompt waiting for an answer. */
  lastLine() {
    for (let k = this.lines.length - 1; k >= 0; k--) if (this.lines[k].trim()) return this.lines[k].trim();
    return "";
  }
}

/** Looks like the program is waiting for the user to type something. */
export function looksLikePrompt(line: string) {
  return /(password|passphrase|pin|verification code|token)[^:]*:\s*$/i.test(line) || /\(yes\/no(\/\[fingerprint\])?\)\??\s*$/i.test(line) || /\[y\/n\]\s*:?\s*$/i.test(line) || /\?\s*$/.test(line);
}

export function isSecretPrompt(line: string) {
  return /(password|passphrase|pin|token|code)/i.test(line) && !/yes\/no/i.test(line);
}

/** Splits a command line like a shell would (quotes and backslashes), for the activity page's command box. */
export function splitArgs(line: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let has = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === quote) quote = null;
      else if (c === "\\" && quote === '"' && i + 1 < line.length) cur += line[++i];
      else cur += c;
    } else if (c === "'" || c === '"') {
      quote = c;
      has = true;
    } else if (c === "\\" && i + 1 < line.length) {
      cur += line[++i];
      has = true;
    } else if (/\s/.test(c)) {
      if (has || cur) out.push(cur);
      cur = "";
      has = false;
    } else {
      cur += c;
    }
  }
  if (has || cur) out.push(cur);
  return out;
}
