// Prints the SVG that one scene function draws: node svg_of.mjs FILE FUNCTION. Their files are TypeScript, which node reads as it is.
const [file, name] = process.argv.slice(2)
const scene = await import(new URL(file, `file://${process.cwd()}/`).href)
process.stdout.write(scene[name]())
