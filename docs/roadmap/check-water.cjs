// Run from any directory with Node 18+. Checks the standalone HTML's own
// handlers with a tiny document double. Visual QA still needs a real browser.
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const assert = require("node:assert/strict");
const source = fs.readFileSync(path.join(__dirname, "water.html"), "utf8");

class Control {
    constructor(text, value) {
        this.textContent = text;
        this.value = value;
        this.children = [];
        this.parts = {};
        this.dataset = {};
        this.style = {};
    }

    add(node) { this.children.push(node); }
    append(node) { this.add(node); }
    setAttribute(name, value) { this[name] = String(value); }
    querySelector(key) { return this.parts[key] ??= new Control(); }
}

const dom = Object.fromEntries(
    [...source.split('<script>')[0].matchAll(/\bid="([^"]+)"/g)]
        .map(match => [match[1], new Control()])
);
dom.data.textContent = source.split('id="data">')[1].split('</script>')[0];
dom.seed.value = -1;
dom.flow.value = 25;
dom.space.value = 100;
const document = {
    getElementById(id) {
        assert.ok(Object.hasOwn(dom, id), "Missing control " + id);
        return dom[id];
    },
    createElement: () => new Control()
};
vm.runInNewContext(source.split("<script>")[1].split("</script>")[0],
    {document, Option: Control}, {timeout: 2000});

const sites = dom.sites.children;
const pools = dom.stock.children;
assert.equal(dom.seed.children.length, 8);
assert.equal(sites.length, 4);
assert.equal(pools.length, 3);
assert.equal(dom.region.textContent, "Kelp forest");
pools[1].onclick();
assert.match(dom.lens.innerHTML, /5\.88/);
sites[2].onclick();
assert.match(dom.headline.innerHTML, /83\.2%/);
assert.match(dom.answer.innerHTML, /7\.7%/);
const data = JSON.parse(dom.data.textContent);
const fields = [r => r.light + r.gas, r => r.loose, r => r.minerals];
let count = 0;
for (let seed = -1; seed < 8; seed++) {
    dom.seed.value = String(seed);
    dom.seed.onchange();
    for (const site of sites) {
        site.onclick();
        const group = data[site.dataset.region];
        const rows = seed < 0 ? group : [group[seed]];
        for (const pool of pools) {
            pool.onclick();
            count++;
            assert.equal(site["aria-pressed"], "true");
            assert.equal(pool["aria-pressed"], "true");
            for (const choices of [sites, pools]) {
                assert.equal(choices.filter(x => x["aria-pressed"] === "true").length, 1);
            }
            const gas = parseFloat(dom.gas.style.width);
            const light = parseFloat(dom.sun.style.width);
            assert.ok(gas >= 0 && light >= 0 && Math.abs(100 - gas - light) < 1e-6);
            assert.doesNotMatch([dom.answer.innerHTML, dom.lens.innerHTML, dom.headline.innerHTML,
                dom.temp.textContent, dom.oxygen.textContent, dom.sulfide.textContent].join(" "),
                /NaN|undefined|Infinity/);
            pools.forEach((item, index) => {
                const width = parseFloat(item.querySelector(".track span").style.width);
                assert.ok(width >= 0 && width <= 100);
                const amounts = rows.map(fields[index]);
                const expected = amounts.reduce((a, b) => a + b, 0) / amounts.length;
                assert.equal(item.querySelector(".num").textContent, expected.toFixed(3));
            });
        }
    }
}
assert.equal(count, 108);
dom.seed.value = -1;
dom.seed.onchange();
sites[1].onclick();
assert.equal(dom.patch.textContent, "Kelp forest");
for (const [flow, space, expected, limit] of [
    [0, 100, "0.000000", /No water/],
    [200, 100, "0.009060", /Intake/],
    [200, 10, "0.001000", /reserve is full/],
    [200, 0, "0.000000", /reserve is full/],
]) {
    dom.flow.value = String(flow);
    dom.flow.oninput();
    dom.space.value = String(space);
    dom.space.oninput();
    assert.equal(dom.stored.textContent, expected);
    assert.match(dom.limit.textContent, limit);
}
dom.flow.value = "25";
dom.space.value = "100";
dom.space.oninput();
const kelp = Number(dom.stored.textContent);
assert.ok(kelp > 0 && kelp < 0.00906);
assert.match(dom.limit.textContent, /could take more/);
sites[3].onclick();
assert.ok(Number(dom.stored.textContent) < kelp);
console.log(count + " field guide states and the intake controls passed with a DOM test double");
