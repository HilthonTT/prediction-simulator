# How the algorithms work

Everything here is written from scratch in `src/`, without dependencies. Each section names its file.

- [The data](#the-data)
- [Decision tree](#decision-tree)
- [Random forest](#random-forest)
- [Logistic regression](#logistic-regression)
- [Nearest neighbors](#nearest-neighbors)
- [Neural network](#neural-network)
- [Missing scores and the ensemble](#missing-scores-and-the-ensemble)
- [Explaining a guess](#explaining-a-guess)
- [Measuring the models](#measuring-the-models)
- [Making up new eggs](#making-up-new-eggs)
- [The hatchery simulation](#the-hatchery-simulation)
- [Finding out if care works](#finding-out-if-care-works)
- [Comparing the rules](#comparing-the-rules)
- [Trying other assumptions](#trying-other-assumptions)
- [What this cannot tell you](#what-this-cannot-tell-you)

## The data

`src/data.rs`

An egg is a row of 21 numbers and a class: `Thriving`, `Frail` or `Dormant`.

| Columns | What | Kind |
| --- | --- | --- |
| 0 to 15 | checkup scores | whole numbers from 1 to 10 |
| 16 | shell pattern | one of four, no order |
| 17 | nest bond | one of four, from none to imprinted |
| 18 | ember rate | whole number |
| 19 | lunar affinity | number from -1 to 1 |
| 20 | yolk glow | one of four, no order |

Text becomes its position in a list, so `Ridged` is 1. A missing score is `NaN`. Scores come in four rounds of four.

## Decision tree

`src/tree.rs`

A tree asks yes or no questions, such as "Heartbeat Rhythm ≤ 6.5?". Yes goes left, no goes right. An egg ends in a leaf, and the training eggs in that leaf decide the answer.

### What makes a good question

A good question leaves two groups that are each as pure as possible. **Gini impurity** measures how mixed a group is, where $p_c$ is the share of class $c$:

$$G = 1 - \sum_c p_c^2$$

It is 0 when all eggs share one class, and 2/3 when three classes are equally common. It equals the chance of being wrong if you label a random egg from the group with the class of another random egg.

A question splits $n$ eggs into $n_L$ and $n_R$. Its score is the average impurity, weighted by size:

$$G_{split} = \frac{n_L G_L + n_R G_R}{n}$$

**Example.** A group has 5 thriving and 5 frail eggs, so $G = 1 - (0.5^2 + 0.5^2) = 0.5$. A question sends 4 thriving and 1 frail egg left, and the rest right. Both sides have $G = 1 - (0.8^2 + 0.2^2) = 0.32$. The impurity drops from 0.5 to 0.32, so this question helps.

### Finding the best question

For each column it may look at:

1. Sort the eggs by that column. All eggs start on the right side.
2. Move them to the left one at a time, and update the class counts of both sides.
3. Between two different values, work out $G_{split}$. Remember the best, with the point halfway between the values as the limit.

Updating counts instead of recounting makes one column cost $O(n \log n)$ for the sort and only $O(n)$ for all limits together.

### When to stop

A node becomes a leaf when it is 8 levels deep, when no question lowers the impurity, or when every question would leave fewer than 3 eggs on a side. Without limits a tree learns every training egg by heart, including the noise.

![One tree in the app: each question splits the eggs, and the blue line is the way of one egg](images/tree.png)

## Random forest

`src/forest.rs`

One tree is unstable: a few other training eggs can change the first question, and with it the whole tree. A forest averages 100 trees, which cancels out much of that. This only works if the trees make *different* mistakes, so there are two sources of chance:

1. **Bagging.** Every tree gets its own sample: as many draws as there are eggs, putting each egg back after its draw.
2. **Random columns.** Every node looks at 5 random columns out of 21. Otherwise most trees would start with the same strong column.

If every tree has variance $\sigma^2$ and two trees have correlation $\rho$, the average of $B$ trees has variance

$$\rho\sigma^2 + \frac{1-\rho}{B}\sigma^2$$

More trees shrink the second part. Only less similar trees shrink the first, which is why the random columns matter.

### The answer

Each tree gives the class shares of the leaf where the egg lands, and the forest averages those. The `watch` command and the screen of a tree show plain votes instead, one per tree, because they are easier to follow.

### Out of bag

The chance that an egg is never drawn for a tree is $(1 - 1/n)^n \approx e^{-1} \approx 37\%$. So each egg has about 37 trees that never saw it. Letting only those vote gives an honest accuracy without a test set. It is the dashed line on the Forest screen. It starts a bit low, because each egg has fewer votes than the full forest would give it.

![The Forest screen, with a hundred trees and the accuracy after each tree](images/forest.png)

## Logistic regression

`src/logistic.rs`

### Preparing the columns

- Shell pattern and yolk glow have no order, so each becomes four yes/no columns.
- Every column is **standardized**: subtract its average and divide by its spread. All columns then have the same scale, so one step size suits them all.

### The model

Each class $c$ has a weight per column and a constant. The total for an egg $x$ is $z_c = w_c \cdot x + b_c$. **Softmax** turns the totals into shares that add up to 1:

$$p_c = \frac{e^{z_c}}{\sum_k e^{z_k}}$$

The code first subtracts the highest total from all of them. That does not change the shares, and it keeps $e^z$ from growing too large for the computer.

### Learning

The weights start at 0. The loss is the average of $-\log p_{y}$, where $y$ is the real class, plus a penalty for large weights. Its slope is simple, "how wrong, times the input":

$$\frac{\partial L}{\partial w_c} = \frac{1}{n}\sum_i (p_{ic} - [y_i = c])\, x_i + \lambda w_c$$

Each of 600 rounds works out this slope over all eggs and takes a step of 0.3 against it (**gradient descent**). The penalty $\lambda = 0.002$ keeps weights small, so no single column takes over. The loss is convex, so there are no wrong valleys to get stuck in.

### Why it does so well here

The model adds up evidence, and the classes in this data differ mostly by higher or lower scores. A tree needs many steps to imitate such a sloped line. You can see the difference on the Accuracy screen.

## Nearest neighbors

`src/knn.rs`

It learns nothing in advance. To judge an egg, it finds the 25 training eggs closest to it and gives their class shares. The distance adds up the squared differences, each divided by the variance $s_j^2$ of its column:

$$d(a, b) = \sum_j \frac{(a_j - b_j)^2}{s_j^2}$$

Missing scores are left out of the sum. Finding the 25 closest does not need a full sort: `select_nth_unstable` only splits the list at the 25th place, in $O(n)$ on average.

It is the weakest of the three real models here. All columns count equally, so noise such as `Tail Coil` disturbs the distance as much as a useful score helps it. It serves as a comparison, and is not part of the final prediction.

## Neural network

`src/network.rs`

The other models are trained once, on eggs that hatched before. The learner starts knowing nothing, and learns from each egg the moment it hatches (**online learning**).

**Inputs.** The same 27 columns as the logistic regression, plus one for each of the 16 scores that says if it is known. A missing score becomes 0, which is the average after scaling. There is no training set to measure averages and spreads on, so both are updated with every egg (**Welford's method**).

**Guess.** Each of the 24 hidden neurons adds up its inputs and bends the total: $h_j = \tanh(\sum_i w_{ji} x_i + b_j)$. The three classes add up the hidden neurons the same way, and softmax turns the totals into shares. The bend lets the network learn shapes that a straight line cannot.

**Learn.** With $p_c$ the share of class $c$, and $y_c$ 1 for the real outcome and 0 for the others:

$$e_c = p_c - y_c \qquad e_j = (1 - h_j^2) \sum_c e_c\, v_{cj}$$

Here $v_{cj}$ is the weight from neuron $j$ to class $c$. So a hidden neuron gets its part of the blame through its weights (**backpropagation**). Every weight then moves by $-0.02$ times the error times its input. A test moves one weight a tiny bit and checks that the loss changes as much as this predicts.

**Memory.** One small step per egg is slow. The learner keeps the last 300 eggs, and reviews 16 random ones after each new egg (**experience replay**). In every lesson it hides the later scores at random, as most nests are given out before all checks are done.

`cargo run --release --example learner` runs 20 hatcheries for 420 days with each rule:

| | Stable scores | Scores rise by 1 in 100 days |
| --- | ---: | ---: |
| Learner right, first 100 eggs | 59.8% | 60.4% |
| Learner right, eggs 2,000 to 2,100 | 74.1% | 69.5% |
| Model right, eggs 2,000 to 2,100 | 78.8% | 45.8% |
| Eggs saved by random picks | 176 | 176 |
| Eggs saved by the model | **403** | 118 |
| Eggs saved by the retrained model | 396 | 326 |
| Eggs saved by the learner | 366 | **341** |

The retrained model learns again every 30 days, from the newest 400 eggs. The other model never does.

## Missing scores and the ensemble

`src/ensemble.rs`

Most incubating eggs miss their later scores. Filling those with averages would make an egg look more ordinary than it is. So there is a separate forest and logistic regression for eggs with 4, 8, 12 and 16 scores:

1. The last known score decides the stage. An egg with scores up to number 7 is in stage 8.
2. Gaps before that point get the training average.
3. The models of that stage judge it. They were trained on those columns only.

The final share is the average of the forest and the logistic regression.

## Explaining a guess

`src/explain.rs`

Click an egg in the hatchery to see which of its scores and traits led to the guess.

The explanation starts from what the model says about other eggs, and turns them into this egg one value at a time. Each time the shares move, the value that was just filled in gets the credit. The order matters, as a score can say less once you know another. So the order is random, and the credit is the average over 200 other eggs, each in two opposite orders. These averages are **Shapley values**.

- **They add up.** The share of an average egg plus all effects is exactly the share of this egg.
- **They work for any model.** Only its answers are needed, so the forest with its logistic regression and the neural network are explained in the same way.
- **Missing scores stay missing**, in the other eggs too. An egg with four checks is only compared with what the model says after four checks.

An effect says what moved the *model*, not what causes an egg to be frail. The other eggs also get mixed with this one, and some of those mixes would never exist.

**Try other scores** asks the model about the same egg with scores you choose.

![An egg that the model gives 80% Frail, with the scores that moved the guess up and down](images/egg.png)

## Measuring the models

`src/metrics.rs`, `src/evaluate.rs`

- **Test set.** A quarter of the hatched eggs is kept apart and never used for training.
- **Cross-validation.** The eggs are divided into 5 parts, and each part is predicted by models trained on the other 4. This happens 3 times in another order, which gives 15 rounds.
- **Confusion table.** Counts what each class was called.
- **Permutation importance.** Shuffles one column between the test eggs and measures how much accuracy drops. If two columns say the same thing, both can look unimportant, as each covers for the other.
- **Calibration.** Groups predictions by their share, and checks if a share of 70% is right about 70% of the time. This matters in the simulation, where shares decide who gets a nest.

![The Accuracy screen, with accuracy, mistakes, the importance of columns and a decision map](images/accuracy.png)

The **decision map** asks the model for thousands of imaginary eggs. Two columns vary, and the others keep their average, or their most common option. The forest shows up as straight steps, the logistic regression as slopes. The map is one slice through 21 dimensions, so a dot in the "wrong" color is not always a mistake.

## Making up new eggs

`src/sim/generator.rs`

The simulation needs endless new eggs that look like the real ones. For each class the generator learns:

- how common the class is,
- the averages $\mu$ and the covariance $\Sigma$ of the 18 numbers, so scores that rise together keep doing so,
- how often each option of the three other traits occurs.

To make an egg, it picks a class by its share and then draws the numbers from a multivariate normal distribution.

### Drawing numbers that vary together

1. **Box-Muller** turns two even random numbers into one from the bell curve: $\sqrt{-2 \ln u_1}\,\cos(2\pi u_2)$. Do this 18 times to get $\epsilon$.
2. **Cholesky decomposition** finds the lower triangle $L$ with $L L^T = \Sigma$.
3. Then $x = \mu + L\epsilon$ has exactly the averages and covariance we want.
4. Scores are rounded and kept within the range of the real eggs.

### The best possible prediction

Because we know the rules, Bayes' theorem gives the best possible shares:

$$P(c \mid x) \propto P(c)\; \mathcal{N}(x \mid \mu_c, \Sigma_c) \prod_t P(t \mid c)$$

A missing score is easy in a normal distribution: leave out its row and column. The rounding of scores is ignored, so this is very close to the best rather than exactly the best. The Accuracy screen shows it as "The true rules". It is a ceiling: the classes overlap, so nobody can predict every egg.

### Is it realistic?

A test trains on real eggs and predicts both kinds. It gets 81.5% of the real test eggs right and 79.9% of the simulated ones, so they are about equally hard. The true rules reach 82.0% on the simulated eggs.

## The hatchery simulation

`src/sim/queue.rs`, `src/sim/hatchery.rs`, `src/sim/log.rs`

### Events instead of ticks

This is a **discrete event simulation**. Between two events nothing changes, so time jumps from one event to the next. Planned events wait in a binary heap, which gives back the earliest in $O(\log n)$. Events at the same time keep the order in which they were planned, so a seed always gives the same story.

| Event | What happens |
| --- | --- |
| Arrival | An egg comes in, and the next arrival is planned |
| Due | An egg joins the line for its next round of checkups |
| Checked | A keeper is done: four more scores are known and the model judges again |
| Evening | Wages, emberwood, and handing out the nests |
| Delivery | Ordered emberwood arrives |
| Hatch | The outcome shows after 14 days, and the hatchling is sold |

The time between arrivals is $-\ln(1-u)/r$ for $r$ eggs a day. This makes arrivals independent of each other (a **Poisson process**): some days are busy, others quiet.

Everything that happens goes into a **log**, with its time and its egg. The apps show it while the hatchery runs, and `cargo run -- log` prints it and saves it to `output/log.csv`.

**Keepers** are a limited resource. Each does 10 rounds a day, and eggs wait in line when all are busy. With too few keepers, eggs hatch before their last round, so the model has to work with less.

**Emberwood** heats the nests. One percent goes damp every day. The village delivers fast at 2 coins, the caravan takes 6 days at 1.2 coins. When the wood runs out, nests stay cold. The keepers order enough for the nests in use, so a rule that leaves nests empty also saves wood.

### What a warm nest does

A nest only helps an egg that would become frail. After $w$ warm days it thrives instead with the chance

$$e \cdot \min(1, w / W)$$

with $e = 0.7$ and $W = 5$ by default. After $W$ days the egg makes room for another. Both numbers are assumptions.

Care can also help some eggs more than others. With a spread $s$, the effect depends on the nest bond $b$, from 0 for none to 3 for imprinted:

$$e_b = e + s \cdot \frac{b - \bar b}{3}$$

It stays between 0 and 1. Here $\bar b$ is the average bond of a frail egg, so the average frail egg keeps the effect $e$. The spread is 0 unless you change it.

### Who gets a nest

| Rule | Picks |
| --- | --- |
| No warm nests | nobody |
| Random eggs | any egg |
| Oldest eggs first | the egg closest to hatching |
| Model picks | the highest $P(\text{Frail}) \cdot \min(1, d / W)$, if $P(\text{Frail})$ is at least 40% |
| Retrained model | the same, with a model that is trained again every 30 days |
| Learner picks | the same, with the shares of the [neural network](#neural-network) |
| Worth the wood | the most coins, if a nest should earn more than it costs |
| Explorer picks | the same, but it has to learn how well care works |
| Perfect knowledge | the same, but it knows which eggs are frail and how well care works |

Here $d$ is the number of warm days the egg can still get. The model has to choose between acting early on a guess, and waiting for more scores until it may be too late.

**What is a nest worth?** A saved egg sells for 100 coins instead of 20. The wood costs 3.6 coins a day. For an egg that gets $d \le W$ warm days:

$$\text{worth} = P(\text{Frail}) \cdot e \cdot \frac{d}{W} \cdot 80 - 3.6\,d$$

With the usual care effect of 70%, a nest pays from $P(\text{Frail}) = 32\%$. At 30% it takes 75%, and at 20% it never pays. The fixed limit of 40% is only right by accident.

![The Hatchery screen, with eggs in warm nests, waiting eggs, hatchlings, and a chart of how the learner gets better](images/hatchery.png)

### Learning on the job

With **Train again every** on, the models train again on the newest eggs. With **Scores change over time** on, scores slowly move, so old eggs become a worse example.

**Eggs to learn from** sets how many of the newest eggs count. Eggs saved in 420 days, over 20 hatcheries that train again every 30 days:

| Newest eggs | Stable scores | Scores rise by 1 in 100 days |
| ---: | ---: | ---: |
| 200 | 383 | **344** |
| 400 | 394 | 326 |
| 800 | 401 | 293 |
| 1,600 | **404** | 268 |

Few eggs follow a changing world, many eggs give a steadier model. The default of 400 is a middle way.

There is a trap here. A nest changes the outcome, so a frail egg that was saved would teach the model that its scores mean "thriving". A model that shapes its own examples like this is called **performative**. There are three ways to deal with the warmed eggs, set with `--warm-lessons`:

- **skip** leaves them out. That is not perfect either: the model picks the frailest-looking eggs for the nests, so those are now rare among its examples.
- **naive** learns how they hatched, and walks into the trap.
- **correct** works out what they would have been. An egg that thrived after warm days was frail with the chance $\frac{P(\text{Frail})\,e}{P(\text{Thriving}) + P(\text{Frail})\,e}$, where $e$ is what the hatchery [believes about care](#finding-out-if-care-works). A random draw with that chance decides its label.

Eggs saved per 100, over 40 hatcheries of 420 days that train again every 30 days:

| Warmed eggs | Retrained, stable | Learner, stable | Retrained, scores rise by 1 in 100 days | Learner, scores rise by 1 in 100 days |
| --- | ---: | ---: | ---: | ---: |
| skip | **16.4** | **15.2** | **13.4** | **14.1** |
| naive | 12.3 | 12.5 | 10.2 | 11.8 |
| correct | **16.4** | 15.0 | 13.2 | 13.6 |

The trap costs up to a quarter of the saved eggs. Correcting the labels repairs that, but does not beat leaving them out: the labels come from the model's own guesses, so they teach it little that is new. That is why skip is the default.

## Finding out if care works

`src/sim/care.rs`

The other rules are told how well care works. The explorer is not, and it has a problem: **nobody ever sees that a nest saved an egg**. An egg that thrives after five warm days may have been fine all along.

But the model said how likely that was. So each egg that had a nest is a clue about the effect $e$. With warmth $w$ from 0 to 1:

| It hatched | Chance of that |
| --- | --- |
| Thriving | $P(\text{Thriving}) + P(\text{Frail})\, e\, w$ |
| Frail | $P(\text{Frail})\,(1 - e\, w)$ |
| Dormant | says nothing, as care does not change it |

The hatchery keeps a chance for each of 41 possible effects, from 0 to 100%. All start equal. After each egg, **Bayes' rule** multiplies every chance by how well that effect explains the egg. There is a separate belief for each nest bond.

### Trying without wasting

If the explorer always used its best guess, a few unlucky eggs could make it give up on care forever. Every evening it draws one random effect from each belief instead, and acts as if that were true. This is **Thompson sampling**. While it is unsure, the draws vary a lot and it tries things. Once it knows, the draws hardly differ, and it stops wasting wood.

Averages over 20 hatcheries where care works for 30% of frail eggs, with a spread of 60 points:

| Nest bond | Really | After 60 days | After 120 days | After 300 days |
| --- | ---: | ---: | ---: | ---: |
| None | 17% | 17% | 15% | 13% |
| Loose | 37% | 36% | 38% | 37% |
| Close | 57% | 50% | 48% | 52% |
| Imprinted | 77% | 64% | 71% | 73% |

![The Care panel, with a band for each nest bond that shows what the explorer believes, and a line for the truth](images/care.png)

The clues are only as good as the model's shares. When scores change and nobody trains the model again, the beliefs drift too low.

![The Log panel, which tells what happened to each egg](images/log.png)

## Comparing the rules

`src/sim/experiment.rs`

Accuracy does not say if a model is useful. The experiment asks what the model *earns*, compared with simple rules. It is a **Monte Carlo simulation**: it plays many hatcheries with other random numbers, and averages them.

- **The same eggs for everyone.** Eggs, their luck and their skipped scores depend only on the seed, never on the rule. Differences then come from the rule and not from luckier eggs (**common random numbers**).
- **Paired differences.** The gain is measured per seed against no nests at all, and only then averaged. This removes most of the noise that all rules share.
- **Certainty.** With $s$ the spread over $n$ runs, the margin is $1.96\, s/\sqrt{n}$. The real average is within it about 95% of the time.

Results of `cargo run -- simulate`, with 10 nests, 20 runs of 120 days:

| Rule | Saved per 100 eggs | Coins gained a day | Nests on frail eggs |
| --- | ---: | ---: | ---: |
| Random eggs | 7.3 ± 0.4 | -7.4 ± 1.7 | 31% |
| Oldest eggs first | 4.8 ± 0.4 | -6.2 ± 1.5 | 32% |
| Model picks | 16.8 ± 0.5 | **33.0 ± 2.5** | 71% |
| Retrained model | 16.7 ± 0.5 | 32.5 ± 2.4 | 71% |
| Learner picks | 13.6 ± 0.5 | 22.8 ± 2.3 | 64% |
| Worth the wood | **16.9 ± 0.6** | 32.7 ± 2.5 | 71% |
| Explorer picks | 16.6 ± 0.6 | 32.0 ± 2.4 | 70% |
| Perfect knowledge | 22.0 ± 0.6 | 57.0 ± 2.5 | 100% |

![The Compare screen, with the frail eggs saved by each rule for 2 to 30 warm nests](images/compare.png)

Three things stand out:

- **A model is worth most when nests are scarce.** With 30 nests there is room for nearly every egg. Then even random picks save more eggs than the model, which skips every egg below 40%. The model still earns more, as it burns less wood.
- **The rule matters as much as the model.** In a first version eggs kept their nest until they hatched. The same model then saved 10.3 eggs per 100 instead of 16.8, because warm eggs kept others out.
- **Knowing what care does is worth little here, and a lot elsewhere.** With these settings the old limit of 40% happens to be fine. When care saves 30% of frail eggs with a spread of 60 points, over 300 days, the model loses 7.4 ± 1.2 coins a day and the explorer gains 2.6 ± 0.8.

## Trying other assumptions

`src/sim/sweep.rs`

The care effect of 70% is made up, so it is worth knowing what happens with another number. A **parameter sweep** runs the whole comparison again for many care effects and drifts. `cargo run --release -- sweep` prints the best rule for each pair, and saves every rule to `output/sweep.csv`.

The rule that gains the most coins a day, with 10 nests and 20 runs of 300 days:

| Frail eggs saved by care | Stable scores | Scores rise by 1 in 100 days | Scores rise by 2 in 100 days |
| ---: | --- | --- | --- |
| 10 to 20% | No warm nests ~ 0.0 | No warm nests ~ 0.0 | No warm nests ~ 0.0 |
| 30% | No warm nests ~ 0.0 | Worth the wood 1.0 | Worth the wood 0.9 |
| 40% | Worth the wood 6.3 | Retrained model 7.2 | Retrained model 5.3 |
| 50% | Worth the wood 16.9 | Retrained model 16.2 | Retrained model 12.1 |
| 70% | Model picks ~ 38.8 | Retrained model 34.3 | Retrained model 25.6 |
| 90% | Model picks ~ 59.4 | Retrained model 51.3 | Retrained model 38.3 |
| 100% | Worth the wood ~ 70.3 | Retrained model 60.4 | Retrained model 44.5 |

- **Winners are compared run by run.** Two rules meet the same eggs, so the difference per run says more than two separate averages. A ~ means that another rule may be just as good, as the lead over it is within the margin.
- **Nests pay off from about 35%.** Below that, saved eggs hardly bring in more than the wood costs.
- **The model does not know how well care works.** It gives a nest to any egg with at least 40% for Frail. At 30% care that loses 6.0 coins a day with stable scores. Worth the wood holds back, and about breaks even. That is why it ties with no nests at all when care does little.
- **Finding out has a price.** When care saves only 10% of frail eggs, the explorer spends 7.8 coins a day on learning that. From 40% on, it stays within a coin a day of the rule that was told.
- **Some winners are luck.** With hundreds of comparisons at 95% certainty, a few are wrong. Trust a region of the table, not one place in it.

## What this cannot tell you

- The data has no eggs that got care. How well a nest works, its prices and its wages are made up. The experiment compares rules *under those assumptions*.
- Simulated eggs come from a simplified copy of the real ones. Doing well on them proves nothing new about real eggs.
- The model in the hatchery learned from the same 1,600 eggs that the generator copies, so its results are on the hopeful side.
