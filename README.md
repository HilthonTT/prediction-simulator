# decision-simulator

Train models to make predictions, then simulate what happens when decisions depend on them.

The example is a dragon hatchery. A random forest and a logistic regression, written from scratch in Rust, predict whether an egg will be `Thriving`, `Frail` or `Dormant`. In the simulation, those predictions decide which eggs get one of the few warm nests.

![Demo of the desktop app: a model gives warm nests to the eggs that look frail, an explorer finds out by trying which eggs a warm nest helps, a log tells what happened, an open egg shows which scores led to its guess, a comparison shows the model saves 2.3 times as many eggs as picking at random, a forest of a hundred trees grows, and one tree shows how it splits the eggs](assets/desktop.gif)

## Is the model worth it?

With 10 warm nests, over 20 simulated hatcheries of 120 days that all get the same eggs:

| Who gets the nests | Frail eggs saved, per 100 hatched | Coins gained a day |
| --- | ---: | ---: |
| Random eggs | 7.3 | -7.4 |
| Oldest eggs first | 4.8 | -6.2 |
| Model picks | 16.8 | **33.0** |
| Retrained model | 16.7 | 32.5 |
| Learner picks | 13.6 | 22.8 |
| Worth the wood | **16.9** | 32.7 |
| Explorer picks | 16.6 | 32.0 |
| Perfect knowledge | 22.0 | 57.0 |

Of the rules that use a model, the learner clearly trails here. The others are too close to call.

This assumes that five warm days save 70% of frail eggs. The data says nothing about care, so that number is made up. You can change it in the app. It matters: warm nests only pay off when they save about 35% of frail eggs or more. Above that, the [best rule hardly depends on it](docs/algorithms.md#trying-other-assumptions).

Two rules look at more than the chance that an egg is frail:

- **Worth the wood** only heats a nest if saving the egg should earn more than the wood costs. When care does nothing, it stops, while the model keeps burning wood.
- **Explorer picks** does the same, but nobody tells it how well care works. It has to find out by trying, for each nest bond.

That matters when care does not help every egg equally. Here a nest saves 30% of frail eggs on average, but far more of those with a strong nest bond, over 300 days:

| Who gets the nests | Coins gained a day |
| --- | ---: |
| Model picks | -7.4 |
| Worth the wood | -2.0 |
| Explorer picks | **2.6** |
| Perfect knowledge | 14.1 |

The learner is a small neural network, also written from scratch. It starts knowing nothing and learns from every egg that hatches. The model beats it as long as the world stays the same. When scores slowly change, a model that nobody trains again falls behind: the learner saves about three times as many eggs. Training the model again every 30 days on the newest 400 eggs repairs most of that. It then saves almost as many eggs as the learner, and earns more.

## How good are the predictions?

Average accuracy over 15 rounds of cross-validation, where every egg is predicted by models that have not seen it:

| Model | Every score known | Scores missing |
| --- | ---: | ---: |
| Always answer Thriving | 47.2% | 47.2% |
| Forest alone | 79.3% | 74.1% |
| Logistic regression alone | 81.6% | 76.0% |
| Both together | 81.4% | 75.8% |

Scores are missing in most real incubating eggs. Adding the logistic regression clearly beats the forest alone, but it does just as well by itself: the difference is smaller than the luck of the split.

When the model gives a share of 80 to 90%, it is right 90% of the time, so `SharePercent` is a little too careful there. Below 70% it is about right.

What both together get right on one test of 400 eggs, with every score known:

| Really | Called Thriving | Called Frail | Called Dormant |
| --- | ---: | ---: | ---: |
| Thriving | **163** | 20 | 9 |
| Frail | 13 | **100** | 11 |
| Dormant | 9 | 12 | **63** |

## Run it

The desktop app is built with [Tauri](https://tauri.app). It needs Rust 1.97 or newer, [Node](https://nodejs.org) 22.12 or newer and the [Tauri packages](https://tauri.app/start/prerequisites/) for your system.

```sh
cd desktop
npm install
npm run tauri dev       # open the desktop app
npm run tauri build     # make an installer
```

Everything else only needs Rust 1.88 or newer.

```sh
cargo run               # test the model, save output/predictions.csv
cargo run -- why 7003   # show what led to the prediction of an egg
cargo run -- simulate   # compare the rules for handing out nests
cargo run -- sweep      # find out when each rule is the best one, takes minutes
cargo run -- log        # run one hatchery and read what happened
cargo run -- evaluate   # compare the models with cross-validation, takes a moment
cargo run -- watch      # open the terminal app (Linux or macOS, 80x24 or larger)
cargo run -- help       # show every command and option
cargo test              # run the tests
```

You can change an egg, or the world it is in:

```sh
cargo run -- why 7003 heartbeat-rhythm=4 shell-pattern=cracked
cargo run -- simulate --nests 10 --drift 1 --days 300
cargo run -- simulate --drift 1 --days 300 --retrain 30 --window 200
cargo run -- simulate --nests 10 --care 30 --spread 60 --days 300   # care helps some eggs more
cargo run -- sweep --care 30,35,40 --drift 0,1
cargo run -- log --rule explorer --spread 60 --days 200 --show nests
cargo run -- watch --rule explorer --spread 60
cargo run --release --example learner   # see how the learner gets better
```

The desktop app has four screens, in light and dark. Switch with `1` to `4`.

- **Hatchery** runs day by day. Eggs take the color of their likely outcome, paler when unsure. Choose who gets the warm nests, and the same eggs play again under that rule. Click an egg to see why it got its guess, what a nest should earn and what happened to it, then try other scores. Press `space` to pause. On the right, switch between the results (`R`), what the nests seem to do (`C`) and a log of everything that happened (`L`). Settings has four worlds to try, such as one where care is useless.
- **Compare** runs hundreds of hatcheries to see which rule works best.
- **Forest** grows all 100 trees. Click one to see its questions, and the way of one egg.
- **Accuracy** compares the models, their mistakes and what they look at.

![Demo of the terminal app: a tree grows, an egg goes through it, then a hatchery runs with its eggs, its results, what it learned about care, and a log](assets/demo.gif)

The terminal app has four views. Switch with `tab` or `1` to `4`, press `?` for all keys and `q` to quit.

- **Map** shows the forest growing. Each bar is a group of eggs in the color of its most common outcome, greyer when mixed. Eggs that answer yes go to the bar below on the left, the rest to the right.
- **Nodes** shows the tree as connected boxes: the question each node splits on, what each leaf predicts, the egg count, Gini impurity and mix of outcomes. Follow yes with `←` and no with `→`, and go back with `↑`.
- **Egg** follows one test egg through a tree to its leaf, and shows how all 100 trees voted.
- **Hatchery** runs a hatchery with its results, what it learned about care, and a log. Change the rule with `←` `→` and the nests with `↑` `↓`, and filter the log with `f`. Press `c` to let care depend on the nest bond.

## How it works

[docs/algorithms.md](docs/algorithms.md) explains every algorithm in detail. In short:

1. Each of the 100 trees gets its own random sample of the eggs.
2. At each split, it tries 5 random features and keeps the question that leaves the least mixed groups (lowest Gini impurity).
3. It stops at 8 levels of questions, or when no split helps.
4. Every tree gives the class shares of the leaf an egg lands in, and the forest averages them.
5. A logistic regression, also written from scratch, adds up weighted scores. It has an equal say with the forest.
6. Most incubating eggs still miss their later scores, so there is a pair of models for the first 4, 8, 12 and 16 scores. The final predictions learn from all 1,600 hatched eggs.

Comparing the rules is a **Monte Carlo** experiment: many random hatcheries, and then the average. Each hatchery is a **discrete event simulation**, which jumps from one event to the next.

The models and the simulation have no dependencies. Only the desktop app uses libraries: [Tauri](https://github.com/tauri-apps/tauri), [React](https://github.com/facebook/react), [Tailwind CSS](https://github.com/tailwindlabs/tailwindcss), [Lucide](https://github.com/lucide-icons/lucide) icons and the [Inter](https://github.com/rsms/inter) font.

Ideas came from [dtreeviz](https://github.com/parrt/dtreeviz) (the tree view), [rfvis](https://github.com/birnbaum/rfvis) (the forest view), [forester](https://github.com/mbillingr/forester) (the decision map), [FxMath Rust ML](https://github.com/FxMathSolution/FxMath_Rust_ML) (out-of-bag accuracy and nearest neighbors), [APLUS ML](https://github.com/som-shahlab/aplus) (judging a model by its decisions), [Open Bandit Pipeline](https://github.com/st-tech/zr-obp) (learning by trying), [CausalML](https://github.com/uber/causalml) and [EconML](https://github.com/py-why/EconML) (who care helps most), [PyEPO](https://github.com/khalil-research/PyEPO) (predicting for a decision), [Performative Prediction](https://github.com/jcperdomo/performative-prediction) (models that change their own examples), [Fish-Hatchery](https://github.com/lizziewilliams09/Fish-Hatchery) (keepers, supplies and vendors) and [sim](https://github.com/ndebuhr/sim) (events). The look of the app was inspired by [yomimi](https://github.com/HilthonTT/yomimi), [NextChat](https://github.com/ChatGPTNextWeb/NextChat), [Cap](https://github.com/CapSoftware/Cap) and [BongoCat](https://github.com/ayangweb/BongoCat). No code was copied.

## Data

`data/dragons/` is made up for practice. `HatchedEggs.csv` has 1,600 eggs with 16 checkup scores and their outcome, `IncubatingEggs.csv` has 400 without an outcome (`NC` means not checked), and `EggInfo.csv` has five more traits for each egg. `Tail Coil`, `Dream Activity` and `Yolk Glow` are random noise.

## License

[MIT](LICENSE)
