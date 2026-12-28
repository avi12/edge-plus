(describeTask, request) => {
  // Runs in a page of a service's site, in a world of its own. It keeps what arrives for one request
  // until it is drained; what the service is asked, and how, is the service's own script.
  const { outcomes } = request;
  // Whoever asked is gone when nobody drained for so long: the switch went off, or Edge+ left.
  const longestWithoutDrain = 5_000;

  // A service's kind gives `takeStep()`, one thing to do for the request, and `takeNews()`, what
  // arrived since the last time.
  class PageTask {
    #outcome = null;
    #isBusy = false;
    #ending = new AbortController();
    #lastDrain = performance.now();

    // Aborted at the end, whatever it was.
    get signal() {
      return this.#ending.signal;
    }

    // What arrived since the last time. That it is asked for shows that somebody still waits, so
    // only here does anything begin, and only from here does a text leave: a script can be run
    // long after Edge+ gave it up, in a page that hung, and the voices may be off by then. For the
    // same reason a drain says until when (in the clock's milliseconds) it is a fresh one.
    drain(id, freshUntil) {
      if (id !== request.id) {
        return "";
      }
      if (Date.now() <= freshUntil) {
        this.#lastDrain = performance.now();
        this.#goOn();
      }
      return JSON.stringify({ ...this.takeNews(), outcome: this.#outcome });
    }

    stop(id) {
      if (id === request.id) {
        this.end();
      }
      return "";
    }

    end(outcome = outcomes.closed) {
      this.#outcome ??= outcome;
      this.#ending.abort();
    }

    // Whether it is over, also because nobody waits any more.
    isOver() {
      if (performance.now() - this.#lastDrain > longestWithoutDrain) {
        this.end();
      }
      return this.#outcome !== null;
    }

    async #goOn() {
      if (this.#isBusy || this.#outcome) {
        return;
      }
      this.#isBusy = true;
      try {
        // The page may have gone elsewhere since it was chosen.
        if (location.origin === request.origin) {
          await this.takeStep();
        } else {
          this.end();
        }
      } catch {
        this.end();
      }
      this.#isBusy = false;
    }
  }

  // One text and one list of voices at a time; they don't end each other. `shared` is what a
  // service's script keeps from one request to the next.
  const page = (globalThis.edgePlusPage ??= { tasks: {}, shared: {} });
  const ServiceTask = describeTask(PageTask, request, page.shared);
  page.tasks[request.kind]?.end();
  page.tasks[request.kind] = new ServiceTask();
  return "";
}
