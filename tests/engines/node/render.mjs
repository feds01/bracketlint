// Renders the templates in the JSON on stdin, as tests/engines/mod.rs sends
// them, in Liquid, with LiquidJS, and in Nunjucks.

import { readFileSync } from "node:fs";

import { Liquid } from "liquidjs";
import nunjucks from "nunjucks";

const liquid = new Liquid();

// Projects often set the options that trim the lines of tags, so a template
// is rendered without them and with them.
const nunjucksEnvironments = [{}, { trimBlocks: true, lstripBlocks: true }].map(
    (options) => new nunjucks.Environment(null, { autoescape: false, ...options }),
);

const engines = {
    liquid: (template, data) => [liquid.parseAndRenderSync(template, data)],
    nunjucks: (template, data) =>
        nunjucksEnvironments.map((environment) => environment.renderString(template, data)),
};

const rendered = JSON.parse(readFileSync(0, "utf8")).map(({ dialect, template, data }) => {
    try {
        return { outputs: engines[dialect](template, data) };
    } catch (error) {
        return { error: error.message };
    }
});

console.log(JSON.stringify(rendered));
