# Editor workflow 0.3.3

The owner approved the 12 before-and-after workflows on 29 December. Integration starts at b670284999 on ux/editor-feel-033. The shared main checkout is behind upstream and contains unrelated work. Leave it untouched. The approved scope, 80 released captures, 12 concepts, input events and plugin worksheet are in the original checkout under output/feel-033.

## In progress

- I am integrating overlap picking, contextual commands, keyboard movement, value traversal and proposal review. Keep commands on Kelvin’s existing dispatch path.
- Independent branches cover board rotation, view-only mode, safe grid alignment, plugin setup, grouped Checks, local placement, Undo, wiring feedback, workspace state and labels. All branch changes need verification in the combined app.
- Replay the saved inputs on b670284999 and the candidate using private demo copies. Record real screenshots, failed paths, accessibility output, checks and any platform limitations. A generated mockup does not prove behavior.

## Evidence

The released Windows 0.3.1 reference is 490a64003e. The app tree of b670284999 matches the inspected source 031b05b1b2. Reproduce the issues on that candidate before calling them fixed.
